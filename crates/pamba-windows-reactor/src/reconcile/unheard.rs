// Pamba's addition to windows-reactor: what a control has reported and the program has not been
// handed yet. A report's message waits its turn behind others, and a drawing one of those makes
// declares what the program knew before it.
use super::*;

/// A property's native value whose report the program has not been handed.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Unheard {
    object: ObjectId,
    property: PropertyId,
    /// The number the next message sent after the report was given: the program has been handed the
    /// report once every message before that one has been.
    until: u64,
}

impl RetainedGraph {
    /// The callback told of `property` of `object` has run, and `next` is the number of the next
    /// message to be sent. An index is left out: what it stands for is its items' to say, which the
    /// same drawing may change.
    pub(crate) fn reported(&mut self, object: ObjectId, property: PropertyId, next: u64) {
        let Some(kind) = self.kind(object) else {
            return;
        };
        if index_contract(kind).is_some_and(|contract| contract.property == property) {
            return;
        }
        self.unheard
            .retain(|unheard| unheard.object != object || unheard.property != property);
        self.unheard.push(Unheard {
            object,
            property,
            until: next,
        });
    }

    /// The program is handed the message numbered `sequence`, every one before it having been.
    pub(crate) fn handed(&mut self, sequence: u64) {
        self.unheard
            .retain(|unheard| unheard.until > sequence.wrapping_add(1));
    }

    pub(super) fn is_unheard(&self, object: ObjectId, property: PropertyId) -> bool {
        self.unheard
            .iter()
            .any(|unheard| unheard.object == object && unheard.property == property)
    }

    /// `declaration` of `object` with each property the program has not been handed as the control
    /// holds it: what the program declares of it is what it knew before. `None` where it has been
    /// handed every one.
    pub(super) fn as_reported(
        &self,
        object: ObjectId,
        declaration: &Declaration,
    ) -> Option<Declaration> {
        if !self.unheard.iter().any(|unheard| unheard.object == object) {
            return None;
        }
        let retained = self.get(object)?;
        let mut held = declaration.clone();
        for property in retained.properties.iter() {
            let declared = declaration
                .properties
                .iter()
                .any(|declared| declared.id == property.id);
            if declared && self.is_unheard(object, property.id) {
                held.properties
                    .upsert(|declared| declared.id == property.id, property.clone());
            }
        }
        Some(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text box drawn as holding `text`.
    fn phone(text: &str) -> Declaration {
        View::from(
            TextBox::new()
                .text(text)
                .on_text_changed(Callback::new(|_: Rc<str>| {})),
        )
        .0
        .object()
    }

    /// What a drawing of `text` writes to the box.
    fn drawn(graph: &mut RetainedGraph, text: &str) -> Option<String> {
        let (mut mutations, mut references) = (Vec::new(), Vec::new());
        let declaration = phone(text);
        let mut planner = Planner {
            retained: graph,
            mutations: &mut mutations,
            references: &mut references,
            virtual_refreshes: None,
        };
        let Some(object) = planner.retained.root else {
            let object = planner.mount(&declaration);
            planner.retained.root = Some(object);
            return None;
        };
        planner.reconcile_object(object, &declaration);
        mutations.into_iter().find_map(|mutation| match mutation {
            Mutation::SetProperties { set, .. } => {
                set.iter()
                    .find_map(|property| match (property.id, &property.value) {
                        (PropertyId::Text, PropertyValue::String(text)) => Some(text.to_string()),
                        _ => None,
                    })
            }
            _ => None,
        })
    }

    /// The box reports that it holds `text`: whether the program is to be told.
    fn reports(graph: &mut RetainedGraph, text: &str) -> bool {
        let object = graph.root.unwrap();
        graph.apply_observation(
            Observation::SetProperty {
                object,
                property: Property {
                    id: PropertyId::Text,
                    value: PropertyValue::String(Rc::from(text)),
                },
            },
            false,
        )
    }

    /// A box the program last knew to hold "072".
    fn stood() -> (RetainedGraph, ObjectId) {
        let mut graph = RetainedGraph::default();
        drawn(&mut graph, "072");
        let object = graph.root.unwrap();
        (graph, object)
    }

    #[test]
    fn a_drawing_made_before_the_program_is_handed_what_she_typed_leaves_it_standing() {
        let (mut graph, object) = stood();
        assert!(reports(&mut graph, "07225552"));
        // Two messages of other news stand before the report's own, numbered 7.
        graph.reported(object, PropertyId::Text, 8);
        for news in [5, 6] {
            graph.handed(news);
            assert_eq!(drawn(&mut graph, "072"), None, "at message {news}");
        }
        graph.handed(7);
        assert_eq!(drawn(&mut graph, "07225552"), None);
    }

    #[test]
    fn an_older_report_handed_while_a_newer_one_waits_leaves_the_newer_standing() {
        let (mut graph, object) = stood();
        assert!(reports(&mut graph, "0722"));
        graph.reported(object, PropertyId::Text, 6);
        assert!(reports(&mut graph, "07225"));
        graph.reported(object, PropertyId::Text, 7);
        graph.handed(5);
        assert_eq!(drawn(&mut graph, "0722"), None);
        graph.handed(6);
        assert_eq!(drawn(&mut graph, "07225"), None);
    }

    #[test]
    fn a_text_the_program_refuses_once_handed_it_is_written_back() {
        let (mut graph, object) = stood();
        assert!(reports(&mut graph, "072x"));
        graph.reported(object, PropertyId::Text, 8);
        graph.handed(6);
        assert_eq!(drawn(&mut graph, "072"), None);
        graph.handed(7);
        assert_eq!(drawn(&mut graph, "072").as_deref(), Some("072"));
    }

    #[test]
    fn a_digit_she_takes_back_before_the_program_is_handed_it_is_reported() {
        let (mut graph, object) = stood();
        assert!(reports(&mut graph, "0723"));
        graph.reported(object, PropertyId::Text, 6);
        assert!(
            reports(&mut graph, "072"),
            "the program is left with the digit she took back"
        );
    }
}
