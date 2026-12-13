use bytemuck::Pod;
use std::{
    io,
    ops::{Deref, Range},
    path::PathBuf,
    ptr::NonNull,
    sync::Arc,
};

/// The parts of a file in memory, one behind the other, like the whole file.
pub struct Mapping(Memory);

impl Mapping {
    pub fn open(parts: &[PathBuf]) -> io::Result<Mapping> {
        Memory::open(parts).map(Mapping)
    }
}

impl Deref for Mapping {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0.bytes()
    }
}

#[cfg(unix)]
struct Memory {
    start: *mut std::ffi::c_void,
    length: usize,
}

#[cfg(unix)]
mod mapped {
    use super::Memory;
    use rustix::mm::{MapFlags, ProtFlags, mmap, mmap_anonymous, munmap};
    use std::{
        fs::File,
        io::{self, Error},
        path::PathBuf,
        ptr::null_mut,
    };

    const PAGE: usize = 4096;

    // SAFETY: the mapping is only read, and unmapped once when its one owner is dropped.
    unsafe impl Send for Memory {}
    unsafe impl Sync for Memory {}

    impl Memory {
        pub fn open(parts: &[PathBuf]) -> io::Result<Memory> {
            let files: Vec<File> =
                parts.iter().map(File::open).collect::<Result<_, _>>()?;
            let sizes = files.iter().map(|file| Ok(file.metadata()?.len() as usize));
            let sizes: Vec<usize> = sizes.collect::<io::Result<_>>()?;
            let (_, inner) = sizes.split_last().ok_or(Error::other("no parts"))?;
            if sizes.contains(&0) || inner.iter().any(|size| size % PAGE != 0) {
                return Err(Error::other("parts of a wrong size"));
            }

            let length = sizes.iter().sum();
            let reserved = MapFlags::PRIVATE | MapFlags::NORESERVE;
            // SAFETY: the system chooses an unused range.
            let start = unsafe {
                mmap_anonymous(null_mut(), length, ProtFlags::empty(), reserved)
            }?;
            let memory = Memory { start, length };

            let mut offset = 0;
            for (file, size) in files.iter().zip(sizes) {
                let flags = MapFlags::SHARED | MapFlags::FIXED;
                // SAFETY: the part lies inside the range reserved above.
                unsafe {
                    mmap(
                        start.byte_add(offset),
                        size,
                        ProtFlags::READ,
                        flags,
                        file,
                        0,
                    )
                }?;
                offset += size;
            }
            Ok(memory)
        }

        pub fn bytes(&self) -> &[u8] {
            // SAFETY: the range is mapped until `self` is dropped, and parts are replaced
            // by new files instead of written to.
            unsafe { std::slice::from_raw_parts(self.start.cast(), self.length) }
        }
    }

    impl Drop for Memory {
        fn drop(&mut self) {
            // SAFETY: nothing borrows the range any more.
            let _ = unsafe { munmap(self.start, self.length) };
        }
    }
}

/// Without a way to map files behind each other they are read, aligned for every row.
#[cfg(not(unix))]
struct Memory {
    words: Vec<u64>,
    length: usize,
}

#[cfg(not(unix))]
impl Memory {
    fn open(parts: &[PathBuf]) -> io::Result<Memory> {
        use std::{fs::File, io::Read};

        let sizes = parts.iter().map(|part| Ok(part.metadata()?.len() as usize));
        let sizes: Vec<usize> = sizes.collect::<io::Result<_>>()?;
        let length = sizes.iter().sum::<usize>();
        let mut words = vec![0_u64; length.div_ceil(size_of::<u64>())];
        let mut rest: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
        for (part, size) in parts.iter().zip(sizes) {
            let (own, others) = rest.split_at_mut(size);
            File::open(part)?.read_exact(own)?;
            rest = others;
        }
        Ok(Memory { words, length })
    }

    fn bytes(&self) -> &[u8] {
        &bytemuck::cast_slice(&self.words)[..self.length]
    }
}

/// Rows of one kind in a mapping.
pub struct Column<T> {
    rows: NonNull<[T]>,
    _mapping: Arc<Mapping>,
}

// SAFETY: a column only gives out shared references to rows that never change.
unsafe impl<T: Sync> Send for Column<T> {}
unsafe impl<T: Sync> Sync for Column<T> {}

impl<T: Pod> Column<T> {
    pub fn new(mapping: &Arc<Mapping>, range: Range<usize>) -> Option<Column<T>> {
        let rows: &[T] = bytemuck::try_cast_slice(mapping.get(range)?).ok()?;
        Some(Column {
            rows: NonNull::from(rows),
            _mapping: mapping.clone(),
        })
    }
}

impl<T> Deref for Column<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        // SAFETY: the rows were checked in `new` and stay where they are as long as the
        // mapping, which lives as long as `self`.
        unsafe { self.rows.as_ref() }
    }
}
