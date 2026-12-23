// Pamba's addition to windows-reactor: the ranges a declared number must lie in, what is told of a
// value outside its range or refused by WinUI, and the read of a declaration against the ranges.
use super::*;

/// A value a drawing declared that is not written to its control or window: it lies outside the
/// range its property takes, or WinUI refused it. The property keeps what it held before, its
/// default where nothing was written to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// What the value was declared for: an element's kind, such as `Grid`, or `Window`.
    pub element: String,
    /// The property, such as `Width`.
    pub property: String,
    /// The value as declared, such as `-8`.
    pub value: String,
    /// Why it is not written.
    pub reason: Refusal,
    /// Where in the declaration the element stands, from the declaration's root, such as
    /// `Border.Content / StackPanel.Children[2] / Grid`; empty where a drawing being applied told
    /// it, which knows the element and not its place.
    pub at: String,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} {} is not drawn",
            self.element, self.property, self.value
        )?;
        if !self.at.is_empty() {
            write!(formatter, " (at {})", self.at)?;
        }
        write!(formatter, ": {}", self.reason)
    }
}

/// Why a declared value is not written.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It lies outside the range its property takes.
    Range(Range),
    /// WinUI refused the write, with this error.
    Windows {
        /// The error's `HRESULT`, as its bits read as `i32`.
        code: i32,
        /// The error's message.
        message: String,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Range(range) => range.fmt(formatter),
            Self::Windows { code, message } => {
                write!(formatter, "WinUI refused it ({code:#010x}: {message})")
            }
        }
    }
}

/// A range a declared number must lie in.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    /// Any finite number.
    Finite,
    /// A finite number of at least 0.
    FiniteNonNegative,
    /// A finite number above 0.
    FinitePositive,
    /// A finite number of at least 0, or NaN, which WinUI reads as Auto.
    SizeOrAuto,
    /// A number of at least 0, infinity included.
    NonNegative,
    /// NaN, which leaves the ratio unset, or a number from 0 to 1.
    RatioOrUnset,
    /// A whole number of at least 0.
    WholeNonNegative,
    /// A whole number above 0.
    WholePositive,
    /// A whole number from 0 to 59.
    Minutes,
    /// A least no greater than its most.
    Ordered,
    /// Bounds whose right and bottom edges a whole number of 32 bits can hold.
    Representable,
    /// A duration a WinUI time span can hold, of under about 29,000 years.
    TimeSpan,
    /// An icon other than a drawn path.
    NoPath,
}

impl fmt::Display for Range {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Finite => "it must be finite",
            Self::FiniteNonNegative => "it must be finite and at least 0",
            Self::FinitePositive => "it must be finite and above 0",
            Self::SizeOrAuto => "it must be finite and at least 0, or NaN for Auto",
            Self::NonNegative => "it must be at least 0",
            Self::RatioOrUnset => "it must be from 0 to 1, or NaN for unset",
            Self::WholeNonNegative => "it must be at least 0",
            Self::WholePositive => "it must be above 0",
            Self::Minutes => "it must be from 0 to 59",
            Self::Ordered => "its least must be no greater than its most",
            Self::Representable => "its right and bottom edges must fit in 32 bits",
            Self::TimeSpan => "it must fit a WinUI time span",
            Self::NoPath => "it must be a symbol, a glyph or an image, not a drawn path",
        })
    }
}

impl Range {
    fn holds(self, value: f64) -> bool {
        match self {
            Self::Finite => value.is_finite(),
            Self::FiniteNonNegative => value.is_finite() && value >= 0.0,
            Self::FinitePositive => value.is_finite() && value > 0.0,
            Self::SizeOrAuto => value.is_nan() || (value.is_finite() && value >= 0.0),
            Self::NonNegative => value >= 0.0,
            Self::RatioOrUnset => value.is_nan() || (0.0..=1.0).contains(&value),
            Self::WholeNonNegative => value >= 0.0,
            Self::WholePositive => value > 0.0,
            Self::Minutes => (0.0..=59.0).contains(&value),
            Self::Ordered | Self::Representable | Self::TimeSpan | Self::NoPath => true,
        }
    }

    pub(crate) fn holds_both(self, first: f64, second: f64) -> bool {
        self.holds(first) && self.holds(second)
    }
}

/// The range `property` of an element of `kind` takes, where it has one.
fn range(kind: ObjectType, property: PropertyId) -> Option<Range> {
    use ObjectType as K;
    use PropertyId as P;
    Some(match (kind, property) {
        // Microsoft's FrameworkElement pages: Width, Height, MinWidth, MinHeight, MaxWidth,
        // MaxHeight.
        (_, P::Width | P::Height) => Range::SizeOrAuto,
        (_, P::MinWidth | P::MinHeight) => Range::FiniteNonNegative,
        (_, P::MaxWidth | P::MaxHeight) => Range::NonNegative,
        // windows-reactor's own: the setters of its release assert these.
        (_, P::GridRow | P::GridColumn) => Range::WholeNonNegative,
        (_, P::GridRowSpan | P::GridColumnSpan) => Range::WholePositive,
        (_, P::Margin) => Range::Finite,
        (_, P::Padding | P::BorderThickness | P::CornerRadius) => Range::FiniteNonNegative,
        (_, P::FontSize) => Range::FinitePositive,
        (K::TextBlock, P::LineHeight) => Range::FiniteNonNegative,
        (K::TextBlock, P::MaxLines) => Range::WholeNonNegative,
        (_, P::StrokeThickness | P::RadiusX | P::RadiusY) => Range::FiniteNonNegative,
        (K::Line, P::X1 | P::X2 | P::Y1 | P::Y2) => Range::Finite,
        (K::NavigationView, P::OpenPaneLength) => Range::FiniteNonNegative,
        (K::ScrollView, P::HorizontalAnchorRatio | P::VerticalAnchorRatio) => Range::RatioOrUnset,
        (K::Slider, P::StepFrequency) => Range::FinitePositive,
        (K::NumberBox, P::SmallChange) => Range::Finite,
        (K::TimePicker, P::MinuteIncrement) => Range::Minutes,
        (K::VariableSizedWrapGrid, P::ItemWidth | P::ItemHeight) => Range::FinitePositive,
        (K::Border, P::Scale) => Range::FiniteNonNegative,
        (K::Border, P::Translation) => Range::Finite,
        (_, P::GridRows | P::GridColumns) => Range::FiniteNonNegative,
        // WinUI's own, read on Windows 11 by setting each value and keeping what it refused.
        (_, P::RowSpacing | P::ColumnSpacing | P::Spacing | P::Opacity) => Range::Finite,
        (K::RepeatButton, P::Delay) => Range::WholeNonNegative,
        (K::RepeatButton, P::Interval) => Range::WholePositive,
        _ => return None,
    })
}

/// The range `value`, declared for `property` of an element of `kind`, lies outside, with the
/// value as told; `None` where it lies inside, or where the property has no range.
pub(crate) fn outside(
    kind: ObjectType,
    property: PropertyId,
    value: &PropertyValue,
) -> Option<(Range, String)> {
    if let PropertyValue::Duration(duration) = value {
        return TimeSpan::try_from(*duration)
            .is_err()
            .then(|| (Range::TimeSpan, format!("{duration:?}")));
    }
    // A tab and a title bar make their icon's element again as their template is applied, and WinUI
    // ends the process where a path's one geometry is given to a second element.
    if let (ObjectType::TabViewItem | ObjectType::TitleBar, PropertyValue::Icon(icon)) =
        (kind, value)
        && let IconValue::Path(path) = icon.value()
    {
        return Some((Range::NoPath, path.to_string()));
    }
    let range = range(kind, property)?;
    let broken = |numbers: &[f64]| numbers.iter().any(|number| !range.holds(single(*number)));
    match value {
        PropertyValue::F64(number) => broken(&[*number]).then(|| (range, number.to_string())),
        PropertyValue::I32(number) => {
            (!range.holds(f64::from(*number))).then(|| (range, number.to_string()))
        }
        PropertyValue::Thickness(value) => {
            broken(&[value.left, value.top, value.right, value.bottom]).then(|| {
                let Thickness {
                    left,
                    top,
                    right,
                    bottom,
                } = value;
                (range, format!("({left}, {top}, {right}, {bottom})"))
            })
        }
        PropertyValue::CornerRadius(value) => broken(&[
            value.top_left,
            value.top_right,
            value.bottom_right,
            value.bottom_left,
        ])
        .then(|| {
            let CornerRadius {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            } = value;
            (
                range,
                format!("({top_left}, {top_right}, {bottom_right}, {bottom_left})"),
            )
        }),
        PropertyValue::Vector2([x, y]) => broken(&[*x, *y]).then(|| (range, format!("({x}, {y})"))),
        PropertyValue::GridLengths(lengths) => {
            lengths.iter().enumerate().find_map(|(at, length)| {
                let size = match length.size {
                    GridLengthSize::Auto => None,
                    GridLengthSize::Pixel(size) | GridLengthSize::Star(size) => Some(size),
                };
                let numbers: Vec<f64> = size
                    .into_iter()
                    .chain(length.min)
                    .chain(length.max)
                    .collect();
                let told = || format!("[{at}] {length:?}");
                if broken(&numbers) {
                    Some((range, told()))
                } else {
                    length
                        .min
                        .zip(length.max)
                        .is_some_and(|(least, most)| least > most)
                        .then(|| (Range::Ordered, told()))
                }
            })
        }
        _ => None,
    }
}

/// `number` as WinUI keeps it, in single precision: a finite double past `f32::MAX` is infinite
/// there, and WinUI refuses it where it refuses infinity.
fn single(number: f64) -> f64 {
    f64::from(number as f32)
}

/// A resource's value as told, where it lies outside the range a thickness or a radius takes.
pub(crate) fn resource_outside(value: &ResourceValue) -> Option<String> {
    let numbers = match value {
        ResourceValue::Color(_) => return None,
        ResourceValue::Thickness(value) => [value.left, value.top, value.right, value.bottom],
        ResourceValue::CornerRadius(value) => [
            value.top_left,
            value.top_right,
            value.bottom_right,
            value.bottom_left,
        ],
    };
    let [first, second, third, fourth] = numbers;
    numbers
        .iter()
        .any(|number| !Range::FiniteNonNegative.holds(single(*number)))
        .then(|| format!("({first}, {second}, {third}, {fourth})"))
}

/// A value a drawing being applied does not write, told by the thread's [`on_refused`].
pub(crate) fn refused_in_drawing(
    kind: ObjectType,
    property: String,
    value: String,
    reason: Refusal,
) {
    tell(Refused {
        element: format!("{kind:?}"),
        property,
        value,
        reason,
        at: String::new(),
    });
}

/// A window's value not applied, told by the thread's [`on_refused`].
pub(crate) fn refused_for_window(property: &str, value: String, range: Range) {
    tell(Refused {
        element: "Window".to_owned(),
        property: property.to_owned(),
        value,
        reason: Refusal::Range(range),
        at: String::new(),
    });
}

thread_local! {
    static TOLD: RefCell<Option<Rc<dyn Fn(Refused)>>> = const { RefCell::new(None) };
}

/// Has `told` called, on this thread, with each value a drawing applied on this thread does not
/// write, in place of the one set before. Where nothing is set, such a value is left unwritten and
/// nothing is told.
pub fn on_refused(told: impl Fn(Refused) + 'static) {
    let told: Rc<dyn Fn(Refused)> = Rc::new(told);
    TOLD.with_borrow_mut(|held| *held = Some(told));
}

fn tell(refused: Refused) {
    // Taken out of the cell for the call, so that `told` may set another.
    if let Some(told) = TOLD.with_borrow(Clone::clone) {
        told(refused);
    }
}

/// Each value `view` declares outside the range its property takes, as a drawing of it would leave
/// unwritten, in the declaration's order. A component's own view is drawn when the component is,
/// and is not read here.
pub fn refused(view: &View) -> Vec<Refused> {
    let mut found = Vec::new();
    read_node(&view.0, "", &mut found);
    found
}

/// Each value `visuals` holds outside the range it takes, as a window given them would leave
/// unapplied.
pub fn refused_visuals(visuals: &WindowVisuals) -> Vec<Refused> {
    let mut found = Vec::new();
    for (property, value, range) in visuals.outside() {
        found.push(Refused {
            element: "Window".to_owned(),
            property: property.to_owned(),
            value,
            reason: Refusal::Range(range),
            at: String::new(),
        });
    }
    found
}

fn read_node(node: &DeclaredNode, at: &str, found: &mut Vec<Refused>) {
    match node {
        DeclaredNode::Object(declaration) => read_declaration(declaration, at, found),
        DeclaredNode::Component { attachments, .. } => {
            if let Some(attachments) = attachments {
                read_attachments(attachments, &join(at, "Component"), found);
            }
        }
        DeclaredNode::Provider(provider) => read_node(&provider.child, at, found),
    }
}

fn read_declaration(declaration: &Declaration, at: &str, found: &mut Vec<Refused>) {
    let kind = declaration.kind;
    let here = join(at, &format!("{kind:?}"));
    for property in declaration.properties.iter() {
        if let PropertyValue::ResourceOverrides(resources) = &property.value {
            for (key, value) in resources.values() {
                if let Some(value) = resource_outside(value) {
                    found.push(Refused {
                        element: format!("{kind:?}"),
                        property: format!("Resources[{key:?}]"),
                        value,
                        reason: Refusal::Range(Range::FiniteNonNegative),
                        at: here.clone(),
                    });
                }
            }
        }
        if let Some((range, value)) = outside(kind, property.id, &property.value) {
            found.push(Refused {
                element: format!("{kind:?}"),
                property: format!("{:?}", property.id),
                value,
                reason: Refusal::Range(range),
                at: here.clone(),
            });
        }
    }
    for relation in declaration.relations.iter() {
        match &relation.value {
            RelationValue::One(Some(child)) => {
                read_node(child, &format!("{here}.{:?}", relation.id), found);
            }
            RelationValue::One(None) => {}
            RelationValue::Many(children) => {
                for (index, child) in children.iter().enumerate() {
                    read_node(child, &format!("{here}.{:?}[{index}]", relation.id), found);
                }
            }
        }
    }
    if let Some(attachments) = &declaration.attachments {
        read_attachments(attachments, &here, found);
    }
}

fn read_attachments(attachments: &DeclaredAttachments, at: &str, found: &mut Vec<Refused>) {
    if let Some(tooltip) = &attachments.tooltip {
        read_node(&tooltip.content, &format!("{at}.ToolTip"), found);
    }
    if let Some(flyout) = &attachments.flyout {
        read_node(&flyout.content, &format!("{at}.Flyout"), found);
    }
    if let Some(dialog) = &attachments.content_dialog {
        read_declaration(&dialog.declaration, &format!("{at}.ContentDialog"), found);
    }
}

fn join(at: &str, step: &str) -> String {
    if at.is_empty() {
        step.to_owned()
    } else {
        format!("{at} / {step}")
    }
}

/// A declared value as told: a number as written, else as its `Debug` writes it.
pub(crate) fn told(value: &PropertyValue) -> String {
    match value {
        PropertyValue::F64(number) => number.to_string(),
        PropertyValue::I32(number) => number.to_string(),
        other => format!("{other:?}"),
    }
}
