//! A region where the work's items stand, whose presses leave the window's access keys to its
//! commands.

use windows_reactor::{Border, View};

/// `view` as a region where the work's items stand, such as a day's visits, what is happening now
/// or a sale's lines. A press inside it takes an access key only where the program names one:
/// its words are the record's own and change with the data, so she could never learn its letter,
/// and the letters go to the commands around it.
#[must_use]
pub fn content(view: impl Into<View>) -> View {
    Border::new().content(view.into()).access_key(None).into()
}
