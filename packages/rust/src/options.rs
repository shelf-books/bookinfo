#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sort {
    Popular,
    Year,
    Newest,
    Title,
    Rating,
}

impl Sort {
    fn name(self) -> &'static str {
        match self {
            Sort::Popular => "popular",
            Sort::Year => "year",
            Sort::Newest => "newest",
            Sort::Title => "title",
            Sort::Rating => "rating",
        }
    }
}

/// Narrows a request. Each method names the options it uses.
///
/// ```
/// use bookinfo::Options;
///
/// let options = Options { tag: Some("fantasy"), limit: Some(5), ..Default::default() };
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct Options<'a> {
    /// Catalogue code like `en` or `de`.
    pub language: Option<&'a str>,
    /// Author id.
    pub author: Option<u32>,
    /// Slug from [`Client::tags`](crate::Client::tags).
    pub tag: Option<&'a str>,
    pub year_from: Option<u32>,
    pub year_to: Option<u32>,
    /// Only books with a cover, or only books without.
    pub cover: Option<bool>,
    pub sort: Option<Sort>,
    pub limit: Option<u32>,
    pub page: Option<u32>,
    /// How many books to skip, instead of `page`.
    pub cursor: Option<u32>,
}

impl Options<'_> {
    pub(crate) fn query(&self) -> Vec<(&'static str, String)> {
        let number = |value: Option<u32>| value.map(|value| value.to_string());
        let pairs = [
            ("language", self.language.map(str::to_string)),
            ("author", number(self.author)),
            ("tag", self.tag.map(str::to_string)),
            ("year_from", number(self.year_from)),
            ("year_to", number(self.year_to)),
            ("cover", self.cover.map(|cover| cover.to_string())),
            ("sort", self.sort.map(|sort| sort.name().to_string())),
            ("limit", number(self.limit)),
            ("page", number(self.page)),
            ("cursor", number(self.cursor)),
        ];
        pairs
            .into_iter()
            .filter_map(|(name, value)| Some((name, value?)))
            .collect()
    }
}
