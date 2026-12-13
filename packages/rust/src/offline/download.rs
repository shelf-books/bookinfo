use super::{
    books::FORMAT,
    library::{Library, catalogues, release_key},
    mapping::Mapping,
};
use crate::{
    Error, Result,
    http::{self, Attempt, Failure, USER_AGENT},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use ureq::Agent;

const BASE_URL: &str = "https://dl.shlf.bid";
const CONNECTIONS: usize = 8;
const RETRIES: u32 = 5;
const BUFFER: usize = 256 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// A part that takes longer is continued by another request.
const BODY_TIMEOUT: Duration = Duration::from_secs(60);
const INDEX: &str = "books.json";
const PENDING_INDEX: &str = "books.json.partial";
const PARTS: &str = "books.bin.";
const FACTS: &str = "facts.jsonl";
const PUBLISHED_FACTS: &str = "lab.jsonl.gz";

type Progress = Box<dyn Fn(u64, u64) + Send + Sync>;

/// What a release says about its database.
#[derive(Deserialize, PartialEq, Serialize)]
pub struct Index {
    format: u32,
    release: String,
    size: u64,
    sha256: String,
    parts: Vec<String>,
}

impl Index {
    fn read(path: &Path) -> Option<Index> {
        serde_json::from_slice(&fs::read(path).ok()?).ok()
    }

    fn directory(&self) -> String {
        format!("catalogue-{}", self.release)
    }

    /// Refuses other formats, and names that would lead out of the directory.
    fn checked(self) -> Result<Index> {
        if self.format != FORMAT {
            let (format, release) = (self.format, &self.release);
            let message = format!("{release} has format {format}, not {FORMAT}");
            return Err(unusable(&message));
        }
        let is_part = |part: &String| {
            let number = part.strip_prefix(PARTS).unwrap_or_default();
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        };
        let is_valid = release_key(&self.release).is_some()
            && !self.parts.is_empty()
            && self.parts.iter().all(is_part);
        is_valid
            .then_some(self)
            .ok_or_else(|| unusable("the index is not valid"))
    }
}

/// Fetches the newest catalogue in parts, several at once.
///
/// Parts that are complete or begun are kept, so a download that was interrupted
/// continues where it stopped. The whole is checked before it is used.
pub struct Downloader {
    agent: Agent,
    base_url: String,
    connections: usize,
    retries: u32,
    has_facts: bool,
    progress: Progress,
}

impl Default for Downloader {
    fn default() -> Self {
        let config = Agent::config_builder()
            .user_agent(USER_AGENT)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(ANSWER_TIMEOUT))
            .timeout_recv_body(Some(BODY_TIMEOUT))
            .http_status_as_error(false);
        Downloader {
            agent: config.build().into(),
            base_url: BASE_URL.to_string(),
            connections: CONNECTIONS,
            retries: RETRIES,
            has_facts: false,
            progress: Box::new(|_, _| {}),
        }
    }
}

impl Downloader {
    pub fn new() -> Self {
        Downloader::default()
    }

    pub fn with_base_url(self, base_url: &str) -> Self {
        let base_url = base_url.trim_end_matches('/').to_string();
        Downloader { base_url, ..self }
    }

    /// How many parts are fetched at once, 8 by default.
    pub fn with_connections(self, connections: usize) -> Self {
        Downloader {
            connections: connections.max(1),
            ..self
        }
    }

    /// Extra attempts for a part that does not get any further, 5 by default.
    pub fn with_retries(self, retries: u32) -> Self {
        Downloader { retries, ..self }
    }

    /// Also fetches the researched facts, for [`Library::with_data`].
    pub fn with_facts(self) -> Self {
        Downloader {
            has_facts: true,
            ..self
        }
    }

    /// Calls `progress` with the bytes there are and the bytes of the whole database,
    /// from several threads.
    pub fn with_progress(
        self,
        progress: impl Fn(u64, u64) + Send + Sync + 'static,
    ) -> Self {
        Downloader {
            progress: Box::new(progress),
            ..self
        }
    }

    /// Brings `directory` up to date and opens the newest catalogue, which replaces older
    /// ones. Asks for nothing but the index if it is already there.
    pub fn download(&self, directory: impl AsRef<Path>) -> Result<Library> {
        let directory = directory.as_ref();
        let index = self.newest()?;
        let catalogue = directory.join(index.directory());
        fs::create_dir_all(&catalogue).map_err(Error::Storage)?;

        let is_new = Index::read(&catalogue.join(INDEX)).as_ref() != Some(&index);
        if is_new {
            self.fetch_catalogue(&index, &catalogue)?;
        }
        let mut library = Library::open(&catalogue)?;
        if self.has_facts {
            if is_new || !directory.join(FACTS).exists() {
                self.fetch_facts(&index, directory)?;
            }
            library = library.with_data(directory)?;
        }
        for (_, older) in catalogues(directory) {
            if older != catalogue {
                clear(&older).map_err(Error::Storage)?;
                let _ = fs::remove_dir(older);
            }
        }
        Ok(library)
    }

    /// The index of the newest release, past caches that may still have an old one.
    fn newest(&self) -> Result<Index> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let url = format!("{}/catalogue/{INDEX}?{}", self.base_url, now.as_secs());
        let body = http::retry(self.retries, || {
            Ok(http::send(self.agent.get(&url))?
                .body_mut()
                .read_to_string()?)
        })?;
        serde_json::from_str::<Index>(&body)
            .map_err(Error::Decode)?
            .checked()
    }

    /// The address of a file of a release. With the checksum in it, caches cannot answer
    /// with the file of another build.
    fn address(&self, index: &Index, file: &str) -> String {
        format!(
            "{}/{}/{file}?{}",
            self.base_url,
            index.directory(),
            index.sha256
        )
    }

    fn fetch_catalogue(&self, index: &Index, catalogue: &Path) -> Result<()> {
        let pending = catalogue.join(PENDING_INDEX);
        if Index::read(&pending).as_ref() != Some(index) {
            clear(catalogue).map_err(Error::Storage)?;
            let content = serde_json::to_vec_pretty(index).map_err(Error::Decode)?;
            fs::write(&pending, content).map_err(Error::Storage)?;
        }
        self.fetch_parts(index, catalogue)?;

        let parts: Vec<_> = index
            .parts
            .iter()
            .map(|part| catalogue.join(part))
            .collect();
        let whole = Mapping::open(&parts).map_err(Error::Storage)?;
        if format!("{:x}", Sha256::digest(&whole[..])) != index.sha256 {
            clear(catalogue).map_err(Error::Storage)?;
            return Err(unusable(
                "the download does not have the published checksum",
            ));
        }
        fs::rename(pending, catalogue.join(INDEX)).map_err(Error::Storage)
    }

    fn fetch_parts(&self, index: &Index, catalogue: &Path) -> Result<()> {
        let received = AtomicU64::new(0);
        let add = |bytes: u64| {
            (self.progress)(received.fetch_add(bytes, Relaxed) + bytes, index.size);
        };
        let next = AtomicUsize::new(0);
        let work = || {
            while let Some(part) = index.parts.get(next.fetch_add(1, Relaxed)) {
                let fetched = self.fetch_part(index, part, catalogue, &add);
                fetched.inspect_err(|_| next.store(index.parts.len(), Relaxed))?;
            }
            Ok(())
        };
        thread::scope(|scope| {
            let workers = self.connections.min(index.parts.len());
            let workers: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
            let mut results = workers.into_iter().map(|worker| worker.join());
            results.try_for_each(|result| result.expect("worker does not panic"))
        })
    }

    fn fetch_part(
        &self,
        index: &Index,
        part: &str,
        catalogue: &Path,
        add: &impl Fn(u64),
    ) -> Result<()> {
        let complete = catalogue.join(part);
        if let Ok(known) = complete.metadata() {
            add(known.len());
            return Ok(());
        }
        let partial = catalogue.join(format!("{part}.partial"));
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&partial);
        let mut file = file.map_err(Error::Storage)?;
        let url = self.address(index, part);
        while !http::retry(self.retries, || self.resume(&url, &mut file))? {}
        add(file.metadata().map_err(Error::Storage)?.len());
        fs::rename(partial, complete).map_err(Error::Storage)
    }

    /// Adds to a part what is missing. Returns whether it is complete: a connection that
    /// breaks or takes too long is no failure as long as each brings something.
    fn resume(&self, url: &str, file: &mut File) -> Attempt<bool> {
        let received = file.metadata().map_err(Error::Storage)?.len();
        let request = self.agent.get(url).header("accept-encoding", "identity");
        let range = format!("bytes={received}-");
        let response = match received {
            0 => http::send(request),
            _ => http::send(request.header("range", range)),
        };
        let is_past_end = matches!(
            &response,
            Err(Failure {
                error: Error::Api { status: 416, .. },
                ..
            })
        );
        if received > 0 && is_past_end {
            file.set_len(0).map_err(Error::Storage)?;
            return Ok(false);
        }
        let response = response?;
        if received > 0 && response.status() != 206 {
            file.set_len(0).map_err(Error::Storage)?;
        }

        file.seek(SeekFrom::End(0)).map_err(Error::Storage)?;
        let mut body = response.into_body().into_reader();
        let mut buffer = vec![0; BUFFER];
        let mut has_more = false;
        loop {
            match body.read(&mut buffer) {
                Ok(0) => return Ok(true),
                Ok(count) => file.write_all(&buffer[..count]).map_err(Error::Storage)?,
                Err(_) if has_more => return Ok(false),
                Err(error) => return Err(ureq::Error::from(error).into()),
            }
            has_more = true;
        }
    }

    fn fetch_facts(&self, index: &Index, directory: &Path) -> Result<()> {
        let partial = directory.join(format!("{FACTS}.partial"));
        let url = self.address(index, PUBLISHED_FACTS);
        http::retry(self.retries, || {
            let body = http::send(self.agent.get(&url))?.into_body().into_reader();
            let mut file = File::create(&partial).map_err(Error::Storage)?;
            io::copy(&mut GzDecoder::new(body), &mut file).map_err(ureq::Error::from)?;
            Ok(())
        })?;
        fs::rename(partial, directory.join(FACTS)).map_err(Error::Storage)
    }
}

/// Deletes a database, complete or not, and nothing else.
fn clear(catalogue: &Path) -> io::Result<()> {
    for file in fs::read_dir(catalogue)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(PARTS) || [INDEX, PENDING_INDEX].contains(&&*name) {
            fs::remove_file(file.path())?;
        }
    }
    Ok(())
}

fn unusable(message: &str) -> Error {
    Error::Storage(io::Error::other(message))
}
