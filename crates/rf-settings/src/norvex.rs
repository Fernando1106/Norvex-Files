//! What this edition, Norvex Files, leaves out of rustyfiles. One switch per part, so that taking a new version of the original
//! touches as little code as possible: the parts stay in the source and are only not offered and never started.

/// The Dock, Start, the desktop and the "Windows shell" mode. Off: Norvex has its own bar, launcher and desktop, and two programs
/// hiding the same taskbar would fight over it.
pub const SHELL_PARTS: bool = false;

/// Where this edition's releases are, and so the only place an update may come from: one from the original's releases would replace
/// Norvex Files with rustyfiles. `.github/workflows/norvex-release.yml` refuses to publish anywhere else.
pub const RELEASES: &str = "https://github.com/Fernando1106/Norvex-Files";

/// The updater. Off in every build but the ones that workflow publishes, which sets the variable: a copy built by hand has no
/// releases behind it, and one that is handed out with the updater off could never be updated.
pub const UPDATES: bool = option_env!("NORVEX_FILES_UPDATES").is_some();

/// The "What's new" pages after an update. Off: they tell the original's news, parts left out here (the Dock) included.
pub const NEWS: bool = false;

/// The original author's community links, bug form, and star / coffee requests. Off: a problem of this edition is not theirs to
/// answer, and money or stars asked for under our name would mislead. The About page credits them instead.
pub const AUTHOR_LINKS: bool = false;

/// The program this one is made from, named where its author is credited (About, the badge of the author's own add-ons).
pub const ORIGINAL: &str = "rustyfiles";
