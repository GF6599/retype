use std::path::Path;
use std::str::FromStr;

/// A language that retype can cut into function and type challenges. A file in any other
/// language still gives line window challenges, with no language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Go,
}

impl Language {
    pub const ALL: [Self; 5] = [
        Self::Rust,
        Self::TypeScript,
        Self::JavaScript,
        Self::Python,
        Self::Go,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Go => "go",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["rs"],
            Self::TypeScript => &["ts", "tsx", "mts", "cts"],
            Self::JavaScript => &["js", "jsx", "mjs", "cjs"],
            Self::Python => &["py", "pyi"],
            Self::Go => &["go"],
        }
    }

    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::ALL
            .into_iter()
            .find(|language| language.extensions().contains(&extension))
    }
}

impl FromStr for Language {
    type Err = String;

    /// Takes the name or the main file extension, in any case.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|language| language.name() == text || language.extensions()[0] == text)
            .ok_or_else(|| {
                let names: Vec<&str> = Self::ALL.iter().map(|language| language.name()).collect();
                format!("expected one of {}", names.join(", "))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_and_an_extension_both_parse() {
        assert_eq!("Rust".parse(), Ok(Language::Rust));
        assert_eq!("ts".parse(), Ok(Language::TypeScript));
        assert_eq!("py".parse(), Ok(Language::Python));
    }

    #[test]
    fn the_language_of_a_file_comes_from_its_extension() {
        assert_eq!(
            Language::of(Path::new("a/b.tsx")),
            Some(Language::TypeScript)
        );
        assert_eq!(
            Language::of(Path::new("setup.mjs")),
            Some(Language::JavaScript)
        );
        assert_eq!(Language::of(Path::new("README.md")), None);
        assert_eq!(Language::of(Path::new("Makefile")), None);
    }
}
