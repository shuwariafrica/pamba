//! What is said of a window held against what is read of it.

use pamba_windows::Role;

/// One thing of a window, as its outline says it or as a screen reader reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thing {
    pub(crate) role: Role,
    pub(crate) name: String,
    /// What it holds. A thing whose text is secret holds none.
    pub(crate) value: Option<String>,
    /// What she chooses among, where it is one of several. Read as none where Windows shows the options only as their
    /// list is opened.
    pub(crate) options: Option<Vec<String>>,
    /// What is said more of it: of an outline, what is wrong with what it holds, or the words that stand in what she
    /// presses where it has a name of its own.
    pub(crate) more: String,
    /// Whether it can be used.
    pub(crate) usable: bool,
}

/// What is held one for one: what a person acts on, and what tells her a figure or a fault.
const HELD: [Role; 16] = [
    Role::Button,
    Role::Link,
    Role::TextField,
    Role::Checkbox,
    Role::Switch,
    Role::Choice,
    Role::Slider,
    Role::Progress,
    Role::Notice,
    Role::Expander,
    Role::Row,
    Role::Tabs,
    Role::ToggleButton,
    Role::DateField,
    Role::NumberField,
    Role::Table,
];

/// Where what is `read` of a window is not what is `said` of it, a line for each place; none where they agree.
///
/// Each of the [`HELD`] kinds is held one for one, in order. Of the rest, each thing said must be read, in order; Windows
/// may read more, such as the words inside a button.
pub(crate) fn differences(said: &[Thing], read: &[Thing]) -> Vec<String> {
    let mut found = Vec::new();
    for role in HELD {
        let of = |things: &[Thing]| -> Vec<Thing> {
            things
                .iter()
                .filter(|thing| thing.role == role)
                .cloned()
                .collect()
        };
        let (said, read) = (of(said), of(read));
        for (said, read) in said.iter().zip(&read) {
            differ(said, read, &mut found);
        }
        for missing in said.iter().skip(read.len()) {
            found.push(format!("{role:?} {:?} is not read", missing.name));
        }
        for more in read.iter().skip(said.len()) {
            found.push(format!("{role:?} {:?} is read and not said", more.name));
        }
    }
    let mut rest = read.iter().filter(|thing| !HELD.contains(&thing.role));
    for thing in said.iter().filter(|thing| !HELD.contains(&thing.role)) {
        let mut ahead = rest.clone();
        if ahead.any(|read| read.role == thing.role && read.name == thing.name) {
            rest = ahead;
        } else {
            found.push(format!("{:?} {:?} is not read", thing.role, thing.name));
        }
    }
    found
}

/// Adds to `found` what is read of one control and is not as it is said.
fn differ(said: &Thing, read: &Thing, found: &mut Vec<String>) {
    let role = said.role;
    let mut add = |what: &str, one: String, other: String| {
        found.push(format!(
            "{role:?} {:?}, its {what}: said {one}, read {other}",
            said.name
        ));
    };
    // Windows says its own word for busy before the name of what moves without end.
    let busy = role == Role::Progress
        && said.value.is_none()
        && read.name.ends_with(&format!(" {}", said.name));
    if said.name != read.name && !busy {
        add(
            "name",
            format!("{:?}", said.name),
            format!("{:?}", read.name),
        );
    }
    let same = if role == Role::DateField {
        figures(said.value.as_deref()) == figures(read.value.as_deref())
    } else {
        said.value == read.value
    };
    if !same {
        add(
            "value",
            format!("{:?}", said.value),
            format!("{:?}", read.value),
        );
    }
    if read.options.is_some() && said.options != read.options {
        add(
            "options",
            format!("{:?}", said.options),
            format!("{:?}", read.options),
        );
    }
    if !read.more.contains(&said.more) {
        add(
            "further words",
            format!("{:?}", said.more),
            format!("{:?}", read.more),
        );
    }
    if said.usable != read.usable {
        add("use", said.usable.to_string(), read.usable.to_string());
    }
}

/// The numbers a day is written with, in no order: an outline writes it one way, and Windows in hers.
fn figures(day: Option<&str>) -> Vec<u32> {
    let parts = day
        .unwrap_or_default()
        .split(|mark: char| !mark.is_ascii_digit());
    let mut figures: Vec<u32> = parts.filter_map(|part| part.parse().ok()).collect();
    figures.sort_unstable();
    figures
}

#[cfg(test)]
mod tests {
    use pamba_windows::Role;

    use super::{Thing, differences};

    fn thing(role: Role, name: &str) -> Thing {
        Thing {
            role,
            name: name.to_owned(),
            value: None,
            options: None,
            more: String::new(),
            usable: true,
        }
    }

    #[test]
    fn words_windows_reads_inside_a_button_are_no_difference() {
        let said = [thing(Role::Button, "Save"), thing(Role::Text, "Sold")];
        let read = [
            thing(Role::Button, "Save"),
            thing(Role::Text, "Save"),
            thing(Role::Text, "Sold"),
        ];
        assert_eq!(differences(&said, &read), Vec::<String>::new());
    }

    #[test]
    fn each_way_a_control_is_read_otherwise_is_told() {
        let said = Thing {
            value: Some("07".to_owned()),
            more: "Too short".to_owned(),
            ..thing(Role::TextField, "Phone")
        };
        let read = Thing {
            usable: false,
            ..thing(Role::TextField, "")
        };
        let told = differences(&[said], &[read]);
        assert_eq!(told.len(), 4, "{told:?}");
    }

    #[test]
    fn a_control_on_one_side_alone_is_told() {
        let pay = [thing(Role::Button, "Pay")];
        assert_eq!(differences(&pay, &[]), ["Button \"Pay\" is not read"]);
        assert_eq!(
            differences(&[], &pay),
            ["Button \"Pay\" is read and not said"]
        );
    }

    #[test]
    fn words_read_in_another_order_or_under_another_role_are_told() {
        let (one, two) = (thing(Role::Text, "One"), thing(Role::Text, "Two"));
        assert_eq!(
            differences(&[one.clone(), two.clone()], &[two, one]).len(),
            1
        );
        assert_eq!(
            differences(
                &[thing(Role::Heading(1), "Visits")],
                &[thing(Role::Text, "Visits")]
            )
            .len(),
            1
        );
    }
}
