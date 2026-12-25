//! The processors the app is released for.

/// Each with a disk image, updates and a checksum in the Cask of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Processor {
    AppleSilicon,
    Intel,
}

impl Processor {
    pub(crate) const ALL: [Processor; 2] = [Processor::AppleSilicon, Processor::Intel];

    /// The target cargo builds for.
    pub(crate) fn target(self) -> &'static str {
        match self {
            Processor::AppleSilicon => "aarch64-apple-darwin",
            Processor::Intel => "x86_64-apple-darwin",
        }
    }

    /// The architecture as `lipo` and the names of a release's files give it.
    pub(crate) fn arch(self) -> &'static str {
        match self {
            Processor::AppleSilicon => "arm64",
            Processor::Intel => "x86_64",
        }
    }
}
