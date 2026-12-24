//! What can be done in a window, as data: for a model that acts for somebody, and for anything
//! else that would do what a hand does without a hand.
//!
//! An [`Outline`] written as JSON is what stands in the window and what each thing takes. An
//! [`Act`] names one thing done to one of those things, by the number the outline gave it.
//! [`Outline::perform`] makes of an act the messages a hand's doing it would send, so there is
//! one way into a program, and what a model may do is what a person may.

use std::fmt::Write as _;

use crate::outline::{Outline, Role, Thing};
use crate::view::{Date, Selection};

/// One thing done in a window. `at` is the place of the thing it is done to among the outline's
/// [things](Outline::things), the first being 0, as the outline's JSON numbers them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Act {
    /// A press of it.
    Press { at: usize },
    /// Its text made to be `text`.
    Type { at: usize, text: String },
    /// Enter in it.
    Enter { at: usize },
    /// The option, the offer or the tab called `option` taken.
    Choose { at: usize, option: String },
    /// The tab called `option` closed.
    Close { at: usize, option: String },
    /// The act called `act` taken from its menu.
    Take { at: usize, act: String },
    /// Its day made to be `day`, as `2027-03-09`, or cleared with none.
    SetDate { at: usize, day: Option<String> },
    /// Its number made to be `number`, or cleared with none.
    SetNumber { at: usize, number: Option<f64> },
    /// It is moved to `value` along its range.
    Slide { at: usize, value: f64 },
    /// A press of its row at `row`.
    PressRow { at: usize, row: usize },
    /// Its rows at `rows` chosen, and no others.
    Select { at: usize, rows: Vec<usize> },
    /// Its first chosen row opened.
    Open { at: usize },
    /// The flyout or the dialog at `at` put down, as Escape does.
    Dismiss { at: usize },
    /// The files at `paths` brought to it from outside the program.
    GiveFiles { at: usize, paths: Vec<String> },
    /// The words `text` brought to it from outside the program.
    GiveText { at: usize, text: String },
    /// The keys `keys` struck, as `Ctrl+K`: on the thing at `at`, or with none, wherever the
    /// keyboard stands in the window.
    Strike { at: Option<usize>, keys: String },
    /// It is taken hold of, moved so far to the right and down, and let go.
    Drag { at: usize, right: f64, down: f64 },
    /// It is carried onto the thing at `onto` and let go: anywhere on it, or with its top left
    /// corner at `place`, so far to the right and down of that thing's own in that thing's own
    /// measure, which is effective pixels and for a plan its units.
    Carry {
        at: usize,
        onto: usize,
        place: Option<(f64, f64)>,
    },
}

impl<M> Outline<M> {
    /// The messages `act` sends, in order: those a hand's doing it would send. None where the
    /// outline has no such thing, or the thing does not take the act now.
    #[must_use]
    pub fn perform(&self, act: &Act) -> Vec<M> {
        let thing = |at: &usize| self.things().get(*at);
        let one = |message: Option<M>| message.into_iter().collect::<Vec<M>>();
        match act {
            Act::Press { at } => one(thing(at).and_then(Thing::press)),
            Act::Type { at, text } => one(thing(at).and_then(|thing| thing.type_text(text))),
            Act::Enter { at } => one(thing(at).and_then(Thing::submit)),
            Act::Choose { at, option } => one(thing(at).and_then(|thing| thing.choose(option))),
            Act::Close { at, option } => one(thing(at).and_then(|thing| thing.close(option))),
            Act::Take { at, act } => one(thing(at).and_then(|thing| thing.take(act))),
            Act::SetDate { at, day } => {
                let day = day.as_deref().map(day_of);
                match day {
                    // A day that is none of the calendar's is no act.
                    Some(None) => Vec::new(),
                    Some(day) => one(thing(at).and_then(|thing| thing.set_date(day))),
                    None => one(thing(at).and_then(|thing| thing.set_date(None))),
                }
            }
            Act::SetNumber { at, number } => {
                one(thing(at).and_then(|thing| thing.set_number(*number)))
            }
            Act::Slide { at, value } => one(thing(at).and_then(|thing| thing.slide(*value))),
            Act::PressRow { at, row } => one(thing(at).and_then(|thing| thing.press_row(*row))),
            Act::Select { at, rows } => {
                let chosen: Selection = rows.iter().copied().collect();
                one(thing(at).and_then(|thing| thing.select(&chosen)))
            }
            Act::Open { at } => one(thing(at).and_then(Thing::open)),
            Act::Dismiss { at } => one(thing(at).and_then(Thing::dismiss)),
            Act::GiveFiles { at, paths } => one(thing(at).and_then(|thing| {
                thing.give_files(paths.iter().map(std::path::PathBuf::from).collect())
            })),
            Act::GiveText { at, text } => one(thing(at).and_then(|thing| thing.give_text(text))),
            Act::Strike { at: Some(at), keys } => one(thing(at).and_then(|thing| {
                let struck = thing.keys.iter().find(|held| held.to_string() == *keys)?;
                thing.strike(*struck)
            })),
            Act::Strike { at: None, keys } => one(self
                .shortcuts()
                .find(|held| held.to_string() == *keys)
                .and_then(|struck| self.strike(struck))),
            Act::Drag { at, right, down } => thing(at)
                .and_then(|thing| thing.drag((*right, *down)))
                .map_or_else(Vec::new, Vec::from),
            Act::Carry { at, onto, place } => {
                let (right, down) = place.unwrap_or_default();
                let landed = crate::view::Landed::at(right, down);
                one(thing(at)
                    .zip(thing(onto))
                    .and_then(|(carried, onto)| carried.carry_to(onto, landed)))
            }
        }
    }

    /// The outline as JSON: the window's title, the keys it answers, and each thing with its
    /// number (`at`), what it is, what it is called, what it holds, and what it takes now
    /// (`can`), which are the names of the [acts](Act) as [`Act::to_json`] writes them.
    ///
    /// ```
    /// use pamba_windows::view::{button, column, text_field};
    /// use pamba_windows::{Act, Outline, Window};
    ///
    /// #[derive(Clone, Debug, PartialEq)]
    /// enum Message {
    ///     Name(String),
    ///     Add,
    /// }
    ///
    /// let window = Window::new(
    ///     "Guests",
    ///     column((
    ///         text_field("").label("Name").on_change(Message::Name),
    ///         button("Add").on_press(Message::Add),
    ///     )),
    /// );
    /// let outline = Outline::of(&window);
    /// assert_eq!(
    ///     outline.to_json(),
    ///     r#"{"window":"Guests","keys":[],"things":[{"at":0,"role":"text field","name":"Name","value":"","can":["type"]},{"at":1,"role":"button","name":"Add","can":["press"]}]}"#
    /// );
    ///
    /// // What a model answers with is an act, which comes to the message her hand would send.
    /// let act = Act::from_json(r#"{"act":"type","at":0,"text":"Asha"}"#);
    /// let sent = act.map(|act| outline.perform(&act));
    /// assert_eq!(sent, Some(vec![Message::Name("Asha".into())]));
    /// ```
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut json = String::from("{\"window\":");
        string(&mut json, self.title());
        json.push_str(",\"keys\":[");
        for (at, keys) in self.shortcuts().enumerate() {
            if at > 0 {
                json.push(',');
            }
            string(&mut json, &keys.to_string());
        }
        json.push_str("],\"things\":[");
        for (at, thing) in self.things().iter().enumerate() {
            if at > 0 {
                json.push(',');
            }
            written(&mut json, at, thing);
        }
        json.push_str("]}");
        json
    }
}

/// One thing of an outline, as JSON.
fn written<M>(json: &mut String, at: usize, thing: &Thing<M>) {
    let _ = write!(json, "{{\"at\":{at},\"role\":");
    string(
        json,
        &match thing.role {
            Role::Heading(level) => format!("heading {level}"),
            role => role.to_string(),
        },
    );
    json.push_str(",\"name\":");
    string(json, &thing.name);
    if thing.depth > 0 {
        let _ = write!(json, ",\"inside\":{}", thing.depth);
    }
    if let Some(value) = &thing.value {
        json.push_str(",\"value\":");
        string(json, value);
    }
    if let Some(wrong) = &thing.wrong {
        json.push_str(",\"wrong\":");
        string(json, wrong);
    }
    if let Some(cannot) = &thing.irreversible {
        json.push_str(",\"irreversible\":");
        string(json, cannot);
    }
    let mut warned = thing
        .menu
        .iter()
        .filter_map(|act| Some((act, thing.irreversible_act(act)?)))
        .peekable();
    if warned.peek().is_some() {
        json.push_str(",\"irreversible_acts\":{");
        for (at, (act, cannot)) in warned.enumerate() {
            if at > 0 {
                json.push(',');
            }
            string(json, act);
            json.push(':');
            string(json, cannot);
        }
        json.push('}');
    }
    for (called, words) in [("options", &thing.options), ("menu", &thing.menu)] {
        if !words.is_empty() {
            let _ = write!(json, ",\"{called}\":[");
            for (at, words) in words.iter().enumerate() {
                if at > 0 {
                    json.push(',');
                }
                string(json, words);
            }
            json.push(']');
        }
    }
    if !thing.keys.is_empty() {
        json.push_str(",\"keys\":[");
        for (at, keys) in thing.keys.iter().enumerate() {
            if at > 0 {
                json.push(',');
            }
            string(json, &keys.to_string());
        }
        json.push(']');
    }
    let can = thing.can();
    if !can.is_empty() {
        json.push_str(",\"can\":[");
        for (at, act) in can.iter().enumerate() {
            if at > 0 {
                json.push(',');
            }
            string(json, act);
        }
        json.push(']');
    }
    json.push('}');
}

/// `words` as a JSON string, added to `json`.
fn string(json: &mut String, words: &str) {
    json.push('"');
    for letter in words.chars() {
        match letter {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            control if control < ' ' => {
                let _ = write!(json, "\\u{:04x}", u32::from(control));
            }
            other => json.push(other),
        }
    }
    json.push('"');
}

/// A day written as `2027-03-09`, where the calendar has it.
fn day_of(written: &str) -> Option<Date> {
    let mut parts = written.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)
}

/// A value of the JSON an act is written in.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Words(String),
    Number(f64),
    Numbers(Vec<f64>),
    /// A list of words; an empty list is read as [`Value::Numbers`] of none.
    Several(Vec<String>),
}

/// Reads the members of one flat JSON object: `None` where `json` is not one.
fn members(json: &str) -> Option<Vec<(String, Value)>> {
    let mut rest = json.trim().strip_prefix('{')?.trim_start();
    let mut members = Vec::new();
    if let Some(after) = rest.strip_prefix('}') {
        return after.trim().is_empty().then_some(members);
    }
    loop {
        let (name, after) = words(rest)?;
        let after = after.trim_start().strip_prefix(':')?.trim_start();
        let (value, after) = value(after)?;
        members.push((name, value));
        let after = after.trim_start();
        if let Some(after) = after.strip_prefix(',') {
            rest = after.trim_start();
        } else {
            let after = after.strip_prefix('}')?;
            return after.trim().is_empty().then_some(members);
        }
    }
}

/// A JSON string at the head of `json`, and what follows it.
fn words(json: &str) -> Option<(String, &str)> {
    let mut letters = json.strip_prefix('"')?.char_indices();
    let mut read = String::new();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Some((read, json.get(at + 2..)?)),
            '\\' => match letters.next()?.1 {
                'n' => read.push('\n'),
                'r' => read.push('\r'),
                't' => read.push('\t'),
                'b' => read.push('\u{8}'),
                'f' => read.push('\u{c}'),
                'u' => {
                    let mut code = 0_u32;
                    for _ in 0..4 {
                        code = code * 16 + letters.next()?.1.to_digit(16)?;
                    }
                    read.push(char::from_u32(code)?);
                }
                other => read.push(other),
            },
            other => read.push(other),
        }
    }
    None
}

/// A number at the head of `json`, and what follows it.
fn number(json: &str) -> Option<(f64, &str)> {
    let end = json
        .find(|letter: char| !(letter.is_ascii_digit() || "+-.eE".contains(letter)))
        .unwrap_or(json.len());
    let read: f64 = json.get(..end)?.parse().ok()?;
    Some((read, json.get(end..)?))
}

/// A value at the head of `json`, and what follows it.
fn value(json: &str) -> Option<(Value, &str)> {
    if let Some(after) = json.strip_prefix("null") {
        return Some((Value::Null, after));
    }
    if json.starts_with('"') {
        return words(json).map(|(read, after)| (Value::Words(read), after));
    }
    if let Some(mut rest) = json.strip_prefix('[') {
        let mut numbers = Vec::new();
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix(']') {
            return Some((Value::Numbers(numbers), after));
        }
        if rest.starts_with('"') {
            let mut several = Vec::new();
            loop {
                let (read, after) = words(rest)?;
                several.push(read);
                let after = after.trim_start();
                if let Some(after) = after.strip_prefix(',') {
                    rest = after.trim_start();
                } else {
                    return Some((Value::Several(several), after.strip_prefix(']')?));
                }
            }
        }
        loop {
            let (read, after) = number(rest)?;
            numbers.push(read);
            let after = after.trim_start();
            if let Some(after) = after.strip_prefix(',') {
                rest = after.trim_start();
            } else {
                return Some((Value::Numbers(numbers), after.strip_prefix(']')?));
            }
        }
    }
    number(json).map(|(read, after)| (Value::Number(read), after))
}

/// A whole number of things, where `number` is one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "checked to be whole and not below nought"
)]
fn whole(number: f64) -> Option<usize> {
    (number.is_finite() && number >= 0.0 && number.fract() == 0.0 && number < 1e15)
        .then_some(number as usize)
}

impl Act {
    /// The act as JSON: one flat object whose `act` names it, as
    /// `{"act":"type","at":2,"text":"500"}`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut json = String::from("{\"act\":");
        let at_of = |json: &mut String, name: &str, at: usize| {
            string(json, name);
            let _ = write!(json, ",\"at\":{at}");
        };
        let said = |json: &mut String, called: &str, words: &str| {
            let _ = write!(json, ",\"{called}\":");
            string(json, words);
        };
        match self {
            Self::Press { at } => at_of(&mut json, "press", *at),
            Self::Type { at, text } => {
                at_of(&mut json, "type", *at);
                said(&mut json, "text", text);
            }
            Self::Enter { at } => at_of(&mut json, "enter", *at),
            Self::Choose { at, option } => {
                at_of(&mut json, "choose", *at);
                said(&mut json, "option", option);
            }
            Self::Close { at, option } => {
                at_of(&mut json, "close", *at);
                said(&mut json, "option", option);
            }
            Self::Take { at, act } => {
                at_of(&mut json, "take", *at);
                said(&mut json, "menu", act);
            }
            Self::SetDate { at, day } => {
                at_of(&mut json, "set date", *at);
                match day {
                    Some(day) => said(&mut json, "day", day),
                    None => json.push_str(",\"day\":null"),
                }
            }
            Self::SetNumber { at, number } => {
                at_of(&mut json, "set number", *at);
                match number {
                    Some(number) => {
                        let _ = write!(json, ",\"number\":{number}");
                    }
                    None => json.push_str(",\"number\":null"),
                }
            }
            Self::Slide { at, value } => {
                at_of(&mut json, "slide", *at);
                let _ = write!(json, ",\"value\":{value}");
            }
            Self::PressRow { at, row } => {
                at_of(&mut json, "press row", *at);
                let _ = write!(json, ",\"row\":{row}");
            }
            Self::Select { at, rows } => {
                at_of(&mut json, "select", *at);
                json.push_str(",\"rows\":[");
                for (place, row) in rows.iter().enumerate() {
                    let _ = write!(json, "{}{row}", if place > 0 { "," } else { "" });
                }
                json.push(']');
            }
            Self::Open { at } => at_of(&mut json, "open", *at),
            Self::Dismiss { at } => at_of(&mut json, "dismiss", *at),
            Self::GiveFiles { at, paths } => {
                at_of(&mut json, "give files", *at);
                json.push_str(",\"paths\":[");
                for (place, path) in paths.iter().enumerate() {
                    if place > 0 {
                        json.push(',');
                    }
                    string(&mut json, path);
                }
                json.push(']');
            }
            Self::GiveText { at, text } => {
                at_of(&mut json, "give text", *at);
                said(&mut json, "text", text);
            }
            Self::Strike { at, keys } => {
                string(&mut json, "strike");
                if let Some(at) = at {
                    let _ = write!(json, ",\"at\":{at}");
                }
                said(&mut json, "keys", keys);
            }
            Self::Drag { at, right, down } => {
                at_of(&mut json, "drag", *at);
                let _ = write!(json, ",\"right\":{right},\"down\":{down}");
            }
            Self::Carry { at, onto, place } => {
                at_of(&mut json, "carry", *at);
                let _ = write!(json, ",\"onto\":{onto}");
                if let Some((right, down)) = place {
                    let _ = write!(json, ",\"right\":{right},\"down\":{down}");
                }
            }
        }
        json.push('}');
        json
    }

    /// The act `json` writes, as [`to_json`](Self::to_json) writes one: `None` where it is no
    /// such object, names no act this crate knows, or lacks what that act needs. What a model
    /// wrote is never trusted further than this: an act read here still does only what the
    /// outline it is [performed](Outline::perform) on takes.
    #[must_use]
    pub fn from_json(json: &str) -> Option<Self> {
        let members = members(json)?;
        let find = |called: &str| {
            members
                .iter()
                .find(|(name, _)| name == called)
                .map(|(_, value)| value)
        };
        let said = |called: &str| match find(called)? {
            Value::Words(words) => Some(words.clone()),
            _ => None,
        };
        let figure = |called: &str| match find(called)? {
            Value::Number(number) => Some(*number),
            _ => None,
        };
        let place = |called: &str| figure(called).and_then(whole);
        let at = place("at");
        Some(match said("act")?.as_str() {
            "press" => Self::Press { at: at? },
            "type" => Self::Type {
                at: at?,
                text: said("text")?,
            },
            "enter" => Self::Enter { at: at? },
            "choose" => Self::Choose {
                at: at?,
                option: said("option")?,
            },
            "close" => Self::Close {
                at: at?,
                option: said("option")?,
            },
            "take" => Self::Take {
                at: at?,
                act: said("menu")?,
            },
            "set date" => Self::SetDate {
                at: at?,
                day: match find("day")? {
                    Value::Null => None,
                    Value::Words(day) => Some(day.clone()),
                    _ => return None,
                },
            },
            "set number" => Self::SetNumber {
                at: at?,
                number: match find("number")? {
                    Value::Null => None,
                    Value::Number(number) => Some(*number),
                    _ => return None,
                },
            },
            "slide" => Self::Slide {
                at: at?,
                value: figure("value")?,
            },
            "press row" => Self::PressRow {
                at: at?,
                row: place("row")?,
            },
            "select" => Self::Select {
                at: at?,
                rows: match find("rows")? {
                    Value::Numbers(rows) => {
                        rows.iter().map(|row| whole(*row)).collect::<Option<_>>()?
                    }
                    _ => return None,
                },
            },
            "open" => Self::Open { at: at? },
            "dismiss" => Self::Dismiss { at: at? },
            "give files" => Self::GiveFiles {
                at: at?,
                paths: match find("paths")? {
                    Value::Several(paths) => paths.clone(),
                    Value::Numbers(none) if none.is_empty() => Vec::new(),
                    _ => return None,
                },
            },
            "give text" => Self::GiveText {
                at: at?,
                text: said("text")?,
            },
            "strike" => Self::Strike {
                at,
                keys: said("keys")?,
            },
            "drag" => Self::Drag {
                at: at?,
                right: figure("right")?,
                down: figure("down")?,
            },
            "carry" => Self::Carry {
                at: at?,
                onto: place("onto")?,
                place: figure("right").zip(figure("down")),
            },
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Act;

    #[test]
    fn every_act_is_read_back_as_it_was_written() {
        let acts = [
            Act::Press { at: 3 },
            Act::Type {
                at: 0,
                text: "She said \"two\"\n\tand left \\ \u{1}".into(),
            },
            Act::Enter { at: 1 },
            Act::Choose {
                at: 2,
                option: "A colour".into(),
            },
            Act::Close {
                at: 2,
                option: "Day".into(),
            },
            Act::Take {
                at: 4,
                act: "Move > Tomorrow".into(),
            },
            Act::SetDate {
                at: 5,
                day: Some("2027-03-09".into()),
            },
            Act::SetDate { at: 5, day: None },
            Act::SetNumber {
                at: 6,
                number: Some(-12.5),
            },
            Act::SetNumber {
                at: 6,
                number: None,
            },
            Act::Slide { at: 7, value: 0.25 },
            Act::PressRow { at: 8, row: 99_999 },
            Act::Select {
                at: 8,
                rows: vec![0, 4, 5],
            },
            Act::Select {
                at: 8,
                rows: Vec::new(),
            },
            Act::Open { at: 8 },
            Act::Dismiss { at: 2 },
            Act::GiveFiles {
                at: 3,
                paths: vec![r"C:\orders\today.csv".into(), "a \"b\".png".into()],
            },
            Act::GiveFiles {
                at: 3,
                paths: Vec::new(),
            },
            Act::GiveText {
                at: 3,
                text: "one\ttwo\nthree".into(),
            },
            Act::Strike {
                at: None,
                keys: "Ctrl+K".into(),
            },
            Act::Strike {
                at: Some(9),
                keys: "Alt+Left".into(),
            },
            Act::Drag {
                at: 10,
                right: 40.0,
                down: -8.5,
            },
            Act::Carry {
                at: 11,
                onto: 12,
                place: None,
            },
            Act::Carry {
                at: 11,
                onto: 12,
                place: Some((11.25, 1.0)),
            },
        ];
        for act in acts {
            assert_eq!(Act::from_json(&act.to_json()), Some(act.clone()), "{act:?}");
        }
    }

    #[test]
    fn what_is_no_act_is_read_as_none() {
        for json in [
            "",
            "press",
            "[1]",
            "{}",
            r#"{"act":"press"}"#,
            r#"{"act":"press","at":-1}"#,
            r#"{"act":"press","at":1.5}"#,
            r#"{"act":"press","at":"1"}"#,
            r#"{"act":"launch","at":1}"#,
            r#"{"act":"type","at":1}"#,
            r#"{"act":"press","at":1} and more"#,
            r#"{"act":"select","at":1,"rows":[1,-2]}"#,
            r#"{"act":"press","at":1e30}"#,
        ] {
            assert_eq!(Act::from_json(json), None, "{json}");
        }
        // Room between the parts, and members it does not know, are let be.
        assert_eq!(
            Act::from_json(" { \"why\" : \"to pay\" , \"act\" : \"press\" , \"at\" : 2 } "),
            Some(Act::Press { at: 2 })
        );
    }
}
