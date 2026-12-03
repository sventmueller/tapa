//! The browser tabs (E22): where words typed into the address field are searched.

pub use ide_core::search_engine::SearchEngine;
use serde::{Deserialize, Serialize};

/// The browser tabs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Browser {
    /// The engine that gets words typed into the address field.
    pub search_engine: SearchEngine,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_section_reads_the_engines_word() {
        let (config, warnings) = crate::Config::parse("version = 1\n[browser]\nsearch_engine = \"startpage\"\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.browser.search_engine, SearchEngine::Startpage);
        let (plain, _) = crate::Config::parse("version = 1\n");
        assert_eq!(plain.browser.search_engine, SearchEngine::DuckDuckGo);
        for engine in SearchEngine::ALL {
            let text = format!("version = 1\n[browser]\nsearch_engine = \"{}\"\n", engine.id());
            assert_eq!(crate::Config::parse(&text).0.browser.search_engine, engine);
        }
    }
}
