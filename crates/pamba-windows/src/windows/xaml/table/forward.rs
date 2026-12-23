//! Every override the table's element and peer do not take, handed to XAML's own: written from
//! the overrides' metadata, one call each.

use windows_collections::{IIterable, IVector, IVectorView};
use windows_core::{HSTRING, IInspectable, Ref, Result};

use super::bindings::{
    AnimationPropertyInfo, AutomationControlType, AutomationHeadingLevel, AutomationLandmarkType,
    AutomationLiveSetting, AutomationNavigationDirection, AutomationOrientation, AutomationPeer,
    AutomationPeerAnnotation, BringIntoViewRequestedEventArgs, DependencyObject,
    IAutomationPeerOverrides, IAutomationPeerOverrides_Impl, IUIElementOverrides,
    IUIElementOverrides_Impl, KeyboardAcceleratorInvokedEventArgs, PatternInterface, Point,
    ProcessKeyboardAcceleratorEventArgs, Rect,
};
use super::{Element_Impl, Peer_Impl};

impl IUIElementOverrides_Impl for Element_Impl {
    fn OnCreateAutomationPeer(&self) -> Result<AutomationPeer> {
        self.peer()
    }
    fn OnDisconnectVisualChildren(&self) -> Result<()> {
        self.base::<IUIElementOverrides>()?
            .OnDisconnectVisualChildren()
    }
    fn FindSubElementsForTouchTargeting(
        &self,
        point: &Point,
        bounding_rect: &Rect,
    ) -> Result<IIterable<IIterable<Point>>> {
        self.base::<IUIElementOverrides>()?
            .FindSubElementsForTouchTargeting(*point, *bounding_rect)
    }
    fn GetChildrenInTabFocusOrder(&self) -> Result<IIterable<DependencyObject>> {
        self.base::<IUIElementOverrides>()?
            .GetChildrenInTabFocusOrder()
    }
    fn OnKeyboardAcceleratorInvoked(
        &self,
        args: Ref<'_, KeyboardAcceleratorInvokedEventArgs>,
    ) -> Result<()> {
        self.base::<IUIElementOverrides>()?
            .OnKeyboardAcceleratorInvoked(args.as_ref())
    }
    fn OnProcessKeyboardAccelerators(
        &self,
        args: Ref<'_, ProcessKeyboardAcceleratorEventArgs>,
    ) -> Result<()> {
        self.base::<IUIElementOverrides>()?
            .OnProcessKeyboardAccelerators(args.as_ref())
    }
    fn OnBringIntoViewRequested(&self, e: Ref<'_, BringIntoViewRequestedEventArgs>) -> Result<()> {
        self.base::<IUIElementOverrides>()?
            .OnBringIntoViewRequested(e.as_ref())
    }
    fn PopulatePropertyInfoOverride(
        &self,
        property_name: &HSTRING,
        animation_property_info: Ref<'_, AnimationPropertyInfo>,
    ) -> Result<()> {
        self.base::<IUIElementOverrides>()?
            .PopulatePropertyInfoOverride(
                &property_name.to_string_lossy(),
                animation_property_info.as_ref(),
            )
    }
}

impl IAutomationPeerOverrides_Impl for Peer_Impl {
    fn GetPatternCore(&self, pattern_interface: PatternInterface) -> Result<IInspectable> {
        self.pattern(pattern_interface)
    }
    fn GetAcceleratorKeyCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetAcceleratorKeyCore()
            .map(HSTRING::from)
    }
    fn GetAccessKeyCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetAccessKeyCore()
            .map(HSTRING::from)
    }
    fn GetAutomationControlTypeCore(&self) -> Result<AutomationControlType> {
        Ok(self.control_type())
    }
    fn GetAutomationIdCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetAutomationIdCore()
            .map(HSTRING::from)
    }
    fn GetBoundingRectangleCore(&self) -> Result<Rect> {
        self.base::<IAutomationPeerOverrides>()?
            .GetBoundingRectangleCore()
    }
    fn GetChildrenCore(&self) -> Result<IVector<AutomationPeer>> {
        self.base::<IAutomationPeerOverrides>()?.GetChildrenCore()
    }
    fn NavigateCore(&self, direction: AutomationNavigationDirection) -> Result<IInspectable> {
        self.base::<IAutomationPeerOverrides>()?
            .NavigateCore(direction)
    }
    fn GetClassNameCore(&self) -> Result<HSTRING> {
        Ok(self.class_name())
    }
    fn GetClickablePointCore(&self) -> Result<Point> {
        self.base::<IAutomationPeerOverrides>()?
            .GetClickablePointCore()
    }
    fn GetHelpTextCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetHelpTextCore()
            .map(HSTRING::from)
    }
    fn GetItemStatusCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetItemStatusCore()
            .map(HSTRING::from)
    }
    fn GetItemTypeCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetItemTypeCore()
            .map(HSTRING::from)
    }
    fn GetLabeledByCore(&self) -> Result<AutomationPeer> {
        self.base::<IAutomationPeerOverrides>()?.GetLabeledByCore()
    }
    fn GetLocalizedControlTypeCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetLocalizedControlTypeCore()
            .map(HSTRING::from)
    }
    fn GetNameCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetNameCore()
            .map(HSTRING::from)
    }
    fn GetOrientationCore(&self) -> Result<AutomationOrientation> {
        self.base::<IAutomationPeerOverrides>()?
            .GetOrientationCore()
    }
    fn HasKeyboardFocusCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .HasKeyboardFocusCore()
    }
    fn IsContentElementCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .IsContentElementCore()
    }
    fn IsControlElementCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .IsControlElementCore()
    }
    fn IsEnabledCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?.IsEnabledCore()
    }
    fn IsKeyboardFocusableCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .IsKeyboardFocusableCore()
    }
    fn IsOffscreenCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?.IsOffscreenCore()
    }
    fn IsPasswordCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?.IsPasswordCore()
    }
    fn IsRequiredForFormCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .IsRequiredForFormCore()
    }
    fn SetFocusCore(&self) -> Result<()> {
        self.base::<IAutomationPeerOverrides>()?.SetFocusCore()
    }
    fn GetPeerFromPointCore(&self, point: &Point) -> Result<AutomationPeer> {
        self.base::<IAutomationPeerOverrides>()?
            .GetPeerFromPointCore(*point)
    }
    fn GetElementFromPointCore(&self, point_in_window_coordinates: &Point) -> Result<IInspectable> {
        self.base::<IAutomationPeerOverrides>()?
            .GetElementFromPointCore(*point_in_window_coordinates)
    }
    fn GetFocusedElementCore(&self) -> Result<IInspectable> {
        self.base::<IAutomationPeerOverrides>()?
            .GetFocusedElementCore()
    }
    fn GetLiveSettingCore(&self) -> Result<AutomationLiveSetting> {
        self.base::<IAutomationPeerOverrides>()?
            .GetLiveSettingCore()
    }
    fn ShowContextMenuCore(&self) -> Result<()> {
        self.base::<IAutomationPeerOverrides>()?
            .ShowContextMenuCore()
    }
    fn GetControlledPeersCore(&self) -> Result<IVectorView<AutomationPeer>> {
        self.base::<IAutomationPeerOverrides>()?
            .GetControlledPeersCore()
    }
    fn GetAnnotationsCore(&self) -> Result<IVector<AutomationPeerAnnotation>> {
        self.base::<IAutomationPeerOverrides>()?
            .GetAnnotationsCore()
    }
    fn GetPositionInSetCore(&self) -> Result<i32> {
        self.base::<IAutomationPeerOverrides>()?
            .GetPositionInSetCore()
    }
    fn GetSizeOfSetCore(&self) -> Result<i32> {
        self.base::<IAutomationPeerOverrides>()?.GetSizeOfSetCore()
    }
    fn GetLevelCore(&self) -> Result<i32> {
        self.base::<IAutomationPeerOverrides>()?.GetLevelCore()
    }
    fn GetLandmarkTypeCore(&self) -> Result<AutomationLandmarkType> {
        self.base::<IAutomationPeerOverrides>()?
            .GetLandmarkTypeCore()
    }
    fn GetLocalizedLandmarkTypeCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetLocalizedLandmarkTypeCore()
            .map(HSTRING::from)
    }
    fn IsPeripheralCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?.IsPeripheralCore()
    }
    fn IsDataValidForFormCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?
            .IsDataValidForFormCore()
    }
    fn GetFullDescriptionCore(&self) -> Result<HSTRING> {
        self.base::<IAutomationPeerOverrides>()?
            .GetFullDescriptionCore()
            .map(HSTRING::from)
    }
    fn GetDescribedByCore(&self) -> Result<IIterable<AutomationPeer>> {
        self.base::<IAutomationPeerOverrides>()?
            .GetDescribedByCore()
    }
    fn GetFlowsToCore(&self) -> Result<IIterable<AutomationPeer>> {
        self.base::<IAutomationPeerOverrides>()?.GetFlowsToCore()
    }
    fn GetFlowsFromCore(&self) -> Result<IIterable<AutomationPeer>> {
        self.base::<IAutomationPeerOverrides>()?.GetFlowsFromCore()
    }
    fn GetCultureCore(&self) -> Result<i32> {
        self.base::<IAutomationPeerOverrides>()?.GetCultureCore()
    }
    fn GetHeadingLevelCore(&self) -> Result<AutomationHeadingLevel> {
        self.base::<IAutomationPeerOverrides>()?
            .GetHeadingLevelCore()
    }
    fn IsDialogCore(&self) -> Result<bool> {
        self.base::<IAutomationPeerOverrides>()?.IsDialogCore()
    }
}
