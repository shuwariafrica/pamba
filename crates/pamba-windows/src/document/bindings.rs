#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2 {
    pub fn AddWebResourceRequestedFilterWithRequestSourceKinds(
        &self,
        uri: &windows_core::HSTRING,
        resourcecontext: CoreWebView2WebResourceContext,
        requestsourcekinds: CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2_Manual>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).AddWebResourceRequestedFilter)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(uri),
                resourcecontext,
                requestsourcekinds,
            )
            .ok()
        }
    }
    pub fn Settings(&self) -> windows_core::Result<CoreWebView2Settings> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Settings)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn BrowserProcessId(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).BrowserProcessId)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn NavigationStarting<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2NavigationStartingEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2NavigationStartingEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).NavigationStarting)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveNavigationStarting,
            ))
        }
    }
    pub fn NavigationCompleted<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2NavigationCompletedEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2NavigationCompletedEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).NavigationCompleted)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveNavigationCompleted,
            ))
        }
    }
    pub fn FrameNavigationStarting<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2NavigationStartingEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2NavigationStartingEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).FrameNavigationStarting)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveFrameNavigationStarting,
            ))
        }
    }
    pub fn PermissionRequested<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2PermissionRequestedEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2PermissionRequestedEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).PermissionRequested)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemovePermissionRequested,
            ))
        }
    }
    pub fn ProcessFailed<F>(&self, handler: F) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2ProcessFailedEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler =
            <TypedEventHandler<Self, CoreWebView2ProcessFailedEventArgs>>::new(move |a0, a1| {
                handler(a0, a1);
                Ok(())
            });
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).ProcessFailed)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveProcessFailed,
            ))
        }
    }
    pub fn NewWindowRequested<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2NewWindowRequestedEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2NewWindowRequestedEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).NewWindowRequested)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveNewWindowRequested,
            ))
        }
    }
    pub fn WebResourceRequested<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(
                windows_core::Ref<Self>,
                windows_core::Ref<CoreWebView2WebResourceRequestedEventArgs>,
            ) + Send
            + Sync
            + 'static,
    {
        let handler = <TypedEventHandler<Self, CoreWebView2WebResourceRequestedEventArgs>>::new(
            move |a0, a1| {
                handler(a0, a1);
                Ok(())
            },
        );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(self).WebResourceRequested)(
                windows_core::Interface::as_raw(self),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                self.clone(),
                token__,
                windows_core::Interface::vtable(self).RemoveWebResourceRequested,
            ))
        }
    }
    pub fn Navigate(&self, uri: &windows_core::HSTRING) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).Navigate)(
                windows_core::Interface::as_raw(self),
                core::mem::transmute_copy(uri),
            )
            .ok()
        }
    }
    pub fn PrintAsync<P0>(
        &self,
        printsettings: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperation<CoreWebView2PrintStatus>>
    where
        P0: windows_core::Param<CoreWebView2PrintSettings>,
    {
        let this = &windows_core::Interface::cast::<ICoreWebView2_16>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).PrintAsync)(
                windows_core::Interface::as_raw(this),
                printsettings.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn PrintToPdfStreamAsync<P0>(
        &self,
        printsettings: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperation<IRandomAccessStream>>
    where
        P0: windows_core::Param<CoreWebView2PrintSettings>,
    {
        let this = &windows_core::Interface::cast::<ICoreWebView2_16>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).PrintToPdfStreamAsync)(
                windows_core::Interface::as_raw(this),
                printsettings.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn LaunchingExternalUriScheme<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(
                windows_core::Ref<Self>,
                windows_core::Ref<CoreWebView2LaunchingExternalUriSchemeEventArgs>,
            ) + Send
            + Sync
            + 'static,
    {
        let this = &windows_core::Interface::cast::<ICoreWebView2_18>(self)?;
        let handler =
            <TypedEventHandler<Self, CoreWebView2LaunchingExternalUriSchemeEventArgs>>::new(
                move |a0, a1| {
                    handler(a0, a1);
                    Ok(())
                },
            );
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(this).LaunchingExternalUriScheme)(
                windows_core::Interface::as_raw(this),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                this.clone(),
                token__,
                windows_core::Interface::vtable(this).RemoveLaunchingExternalUriScheme,
            ))
        }
    }
    pub fn Environment(&self) -> windows_core::Result<CoreWebView2Environment> {
        let this = &windows_core::Interface::cast::<ICoreWebView2_2>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).Environment)(
                windows_core::Interface::as_raw(this),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn DownloadStarting<F>(
        &self,
        handler: F,
    ) -> windows_core::Result<windows_core::EventRevoker>
    where
        F: Fn(windows_core::Ref<Self>, windows_core::Ref<CoreWebView2DownloadStartingEventArgs>)
            + Send
            + Sync
            + 'static,
    {
        let this = &windows_core::Interface::cast::<ICoreWebView2_4>(self)?;
        let handler =
            <TypedEventHandler<Self, CoreWebView2DownloadStartingEventArgs>>::new(move |a0, a1| {
                handler(a0, a1);
                Ok(())
            });
        unsafe {
            let mut result__ = core::mem::zeroed();
            let token__ = (windows_core::Interface::vtable(this).DownloadStarting)(
                windows_core::Interface::as_raw(this),
                windows_core::Interface::as_raw(&handler),
                &mut result__,
            )
            .map(|| result__)?;
            Ok(windows_core::EventRevoker::new(
                this.clone(),
                token__,
                windows_core::Interface::vtable(this).RemoveDownloadStarting,
            ))
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2 {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2>();
}
unsafe impl windows_core::Interface for CoreWebView2 {
    type Vtable = <ICoreWebView2 as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <ICoreWebView2 as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2 {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2";
}
unsafe impl Send for CoreWebView2 {}
unsafe impl Sync for CoreWebView2 {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2DownloadStartingEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2DownloadStartingEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2DownloadStartingEventArgs {
    pub fn SetCancel(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetCancel)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2DownloadStartingEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2DownloadStartingEventArgs>();
}
unsafe impl windows_core::Interface for CoreWebView2DownloadStartingEventArgs {
    type Vtable = <ICoreWebView2DownloadStartingEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2DownloadStartingEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2DownloadStartingEventArgs {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2DownloadStartingEventArgs";
}
unsafe impl Send for CoreWebView2DownloadStartingEventArgs {}
unsafe impl Sync for CoreWebView2DownloadStartingEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2Environment(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2Environment,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2Environment {
    pub fn CreateWebResourceResponse<P0>(
        &self,
        content: P0,
        statuscode: i32,
        reasonphrase: &windows_core::HSTRING,
        headers: &windows_core::HSTRING,
    ) -> windows_core::Result<CoreWebView2WebResourceResponse>
    where
        P0: windows_core::Param<IRandomAccessStream>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CreateWebResourceResponse)(
                windows_core::Interface::as_raw(self),
                content.param().abi(),
                statuscode,
                core::mem::transmute_copy(reasonphrase),
                core::mem::transmute_copy(headers),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn CreatePrintSettings(&self) -> windows_core::Result<CoreWebView2PrintSettings> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Environment6>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).CreatePrintSettings)(
                windows_core::Interface::as_raw(this),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2Environment {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2Environment>();
}
unsafe impl windows_core::Interface for CoreWebView2Environment {
    type Vtable = <ICoreWebView2Environment as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <ICoreWebView2Environment as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2Environment {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2Environment";
}
unsafe impl Send for CoreWebView2Environment {}
unsafe impl Sync for CoreWebView2Environment {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2LaunchingExternalUriSchemeEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2LaunchingExternalUriSchemeEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2LaunchingExternalUriSchemeEventArgs {
    pub fn SetCancel(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetCancel)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2LaunchingExternalUriSchemeEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2LaunchingExternalUriSchemeEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2LaunchingExternalUriSchemeEventArgs {
    type Vtable =
        <ICoreWebView2LaunchingExternalUriSchemeEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2LaunchingExternalUriSchemeEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2LaunchingExternalUriSchemeEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2LaunchingExternalUriSchemeEventArgs";
}
unsafe impl Send for CoreWebView2LaunchingExternalUriSchemeEventArgs {}
unsafe impl Sync for CoreWebView2LaunchingExternalUriSchemeEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2NavigationCompletedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2NavigationCompletedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2NavigationCompletedEventArgs {
    pub fn IsSuccess(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IsSuccess)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn WebErrorStatus(&self) -> windows_core::Result<CoreWebView2WebErrorStatus> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).WebErrorStatus)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn NavigationId(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).NavigationId)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2NavigationCompletedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2NavigationCompletedEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2NavigationCompletedEventArgs {
    type Vtable = <ICoreWebView2NavigationCompletedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2NavigationCompletedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2NavigationCompletedEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2NavigationCompletedEventArgs";
}
unsafe impl Send for CoreWebView2NavigationCompletedEventArgs {}
unsafe impl Sync for CoreWebView2NavigationCompletedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2NavigationStartingEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2NavigationStartingEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2NavigationStartingEventArgs {
    pub fn Uri(&self) -> windows_core::Result<windows_core::HSTRING> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Uri)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| core::mem::transmute(result__))
        }
    }
    pub fn SetCancel(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetCancel)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn NavigationId(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).NavigationId)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2NavigationStartingEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2NavigationStartingEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2NavigationStartingEventArgs {
    type Vtable = <ICoreWebView2NavigationStartingEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2NavigationStartingEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2NavigationStartingEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2NavigationStartingEventArgs";
}
unsafe impl Send for CoreWebView2NavigationStartingEventArgs {}
unsafe impl Sync for CoreWebView2NavigationStartingEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2NewWindowRequestedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2NewWindowRequestedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2NewWindowRequestedEventArgs {
    pub fn SetHandled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetHandled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2NewWindowRequestedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2NewWindowRequestedEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2NewWindowRequestedEventArgs {
    type Vtable = <ICoreWebView2NewWindowRequestedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2NewWindowRequestedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2NewWindowRequestedEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2NewWindowRequestedEventArgs";
}
unsafe impl Send for CoreWebView2NewWindowRequestedEventArgs {}
unsafe impl Sync for CoreWebView2NewWindowRequestedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2PermissionRequestedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2PermissionRequestedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2PermissionRequestedEventArgs {
    pub fn SetState(&self, value: CoreWebView2PermissionState) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetState)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2PermissionRequestedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2PermissionRequestedEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2PermissionRequestedEventArgs {
    type Vtable = <ICoreWebView2PermissionRequestedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2PermissionRequestedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2PermissionRequestedEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2PermissionRequestedEventArgs";
}
unsafe impl Send for CoreWebView2PermissionRequestedEventArgs {}
unsafe impl Sync for CoreWebView2PermissionRequestedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2PermissionState(pub i32);
impl CoreWebView2PermissionState {
    pub const Default: Self = Self(0);
    pub const Allow: Self = Self(1);
    pub const Deny: Self = Self(2);
}
impl windows_core::imp::TypeKind for CoreWebView2PermissionState {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2PermissionState {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2PermissionState;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2PermissionState",
    );
}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2PrintOrientation(pub i32);
impl CoreWebView2PrintOrientation {
    pub const Portrait: Self = Self(0);
    pub const Landscape: Self = Self(1);
}
impl windows_core::imp::TypeKind for CoreWebView2PrintOrientation {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2PrintOrientation {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2PrintOrientation;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2PrintOrientation",
    );
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2PrintSettings(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2PrintSettings,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2PrintSettings {
    pub fn SetOrientation(&self, value: CoreWebView2PrintOrientation) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetOrientation)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetScaleFactor(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetScaleFactor)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetPageWidth(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetPageWidth)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetPageHeight(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetPageHeight)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetMarginTop(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMarginTop)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetMarginBottom(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMarginBottom)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetMarginLeft(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMarginLeft)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetMarginRight(&self, value: f64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetMarginRight)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetShouldPrintBackgrounds(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetShouldPrintBackgrounds)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetShouldPrintHeaderAndFooter(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetShouldPrintHeaderAndFooter)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetPageRanges(&self, value: &windows_core::HSTRING) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2PrintSettings2>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetPageRanges)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(value),
            )
            .ok()
        }
    }
    pub fn SetCopies(&self, value: i32) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2PrintSettings2>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetCopies)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
    pub fn SetPrinterName(&self, value: &windows_core::HSTRING) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2PrintSettings2>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetPrinterName)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(value),
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2PrintSettings {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2PrintSettings>();
}
unsafe impl windows_core::Interface for CoreWebView2PrintSettings {
    type Vtable = <ICoreWebView2PrintSettings as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <ICoreWebView2PrintSettings as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2PrintSettings {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2PrintSettings";
}
unsafe impl Send for CoreWebView2PrintSettings {}
unsafe impl Sync for CoreWebView2PrintSettings {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2PrintStatus(pub i32);
impl CoreWebView2PrintStatus {
    pub const Succeeded: Self = Self(0);
    pub const PrinterUnavailable: Self = Self(1);
    pub const OtherError: Self = Self(2);
}
impl windows_core::imp::TypeKind for CoreWebView2PrintStatus {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2PrintStatus {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2PrintStatus;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2PrintStatus",
    );
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2ProcessFailedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2ProcessFailedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2ProcessFailedEventArgs {
    pub fn ProcessFailedKind(&self) -> windows_core::Result<CoreWebView2ProcessFailedKind> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).ProcessFailedKind)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2ProcessFailedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2ProcessFailedEventArgs>();
}
unsafe impl windows_core::Interface for CoreWebView2ProcessFailedEventArgs {
    type Vtable = <ICoreWebView2ProcessFailedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2ProcessFailedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2ProcessFailedEventArgs {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2ProcessFailedEventArgs";
}
unsafe impl Send for CoreWebView2ProcessFailedEventArgs {}
unsafe impl Sync for CoreWebView2ProcessFailedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2ProcessFailedKind(pub i32);
impl CoreWebView2ProcessFailedKind {
    pub const BrowserProcessExited: Self = Self(0);
    pub const RenderProcessExited: Self = Self(1);
    pub const RenderProcessUnresponsive: Self = Self(2);
    pub const FrameRenderProcessExited: Self = Self(3);
    pub const UtilityProcessExited: Self = Self(4);
    pub const SandboxHelperProcessExited: Self = Self(5);
    pub const GpuProcessExited: Self = Self(6);
    pub const PpapiPluginProcessExited: Self = Self(7);
    pub const PpapiBrokerProcessExited: Self = Self(8);
    pub const UnknownProcessExited: Self = Self(9);
}
impl windows_core::imp::TypeKind for CoreWebView2ProcessFailedKind {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2ProcessFailedKind {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2ProcessFailedKind;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2ProcessFailedKind",
    );
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2Settings(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2Settings,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2Settings {
    pub fn SetIsScriptEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsScriptEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsWebMessageEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsWebMessageEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetAreDefaultScriptDialogsEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetAreDefaultScriptDialogsEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsStatusBarEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsStatusBarEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetAreDevToolsEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetAreDevToolsEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetAreDefaultContextMenusEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetAreDefaultContextMenusEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetAreHostObjectsAllowed(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetAreHostObjectsAllowed)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsBuiltInErrorPageEnabled(&self, value: bool) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetIsBuiltInErrorPageEnabled)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn SetAreBrowserAcceleratorKeysEnabled(&self, value: bool) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Settings3>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetAreBrowserAcceleratorKeysEnabled)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsPasswordAutosaveEnabled(&self, value: bool) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Settings4>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetIsPasswordAutosaveEnabled)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsGeneralAutofillEnabled(&self, value: bool) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Settings4>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetIsGeneralAutofillEnabled)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsSwipeNavigationEnabled(&self, value: bool) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Settings6>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetIsSwipeNavigationEnabled)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
    pub fn SetIsReputationCheckingRequired(&self, value: bool) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<ICoreWebView2Settings8>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).SetIsReputationCheckingRequired)(
                windows_core::Interface::as_raw(this),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2Settings {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2Settings>();
}
unsafe impl windows_core::Interface for CoreWebView2Settings {
    type Vtable = <ICoreWebView2Settings as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <ICoreWebView2Settings as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2Settings {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2Settings";
}
unsafe impl Send for CoreWebView2Settings {}
unsafe impl Sync for CoreWebView2Settings {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2WebErrorStatus(pub i32);
impl CoreWebView2WebErrorStatus {
    pub const Unknown: Self = Self(0);
    pub const CertificateCommonNameIsIncorrect: Self = Self(1);
    pub const CertificateExpired: Self = Self(2);
    pub const ClientCertificateContainsErrors: Self = Self(3);
    pub const CertificateRevoked: Self = Self(4);
    pub const CertificateIsInvalid: Self = Self(5);
    pub const ServerUnreachable: Self = Self(6);
    pub const Timeout: Self = Self(7);
    pub const ErrorHttpInvalidServerResponse: Self = Self(8);
    pub const ConnectionAborted: Self = Self(9);
    pub const ConnectionReset: Self = Self(10);
    pub const Disconnected: Self = Self(11);
    pub const CannotConnect: Self = Self(12);
    pub const HostNameNotResolved: Self = Self(13);
    pub const OperationCanceled: Self = Self(14);
    pub const RedirectFailed: Self = Self(15);
    pub const UnexpectedError: Self = Self(16);
    pub const ValidAuthenticationCredentialsRequired: Self = Self(17);
    pub const ValidProxyAuthenticationRequired: Self = Self(18);
}
impl windows_core::imp::TypeKind for CoreWebView2WebErrorStatus {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2WebErrorStatus {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2WebErrorStatus;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2WebErrorStatus",
    );
}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2WebResourceContext(pub i32);
impl CoreWebView2WebResourceContext {
    pub const All: Self = Self(0);
    pub const Document: Self = Self(1);
    pub const Stylesheet: Self = Self(2);
    pub const Image: Self = Self(3);
    pub const Media: Self = Self(4);
    pub const Font: Self = Self(5);
    pub const Script: Self = Self(6);
    pub const XmlHttpRequest: Self = Self(7);
    pub const Fetch: Self = Self(8);
    pub const TextTrack: Self = Self(9);
    pub const EventSource: Self = Self(10);
    pub const Websocket: Self = Self(11);
    pub const Manifest: Self = Self(12);
    pub const SignedExchange: Self = Self(13);
    pub const Ping: Self = Self(14);
    pub const CspViolationReport: Self = Self(15);
    pub const Other: Self = Self(16);
}
impl windows_core::imp::TypeKind for CoreWebView2WebResourceContext {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2WebResourceContext {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2WebResourceContext;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2WebResourceContext",
    );
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2WebResourceRequest(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2WebResourceRequest,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2WebResourceRequest {
    pub fn Uri(&self) -> windows_core::Result<windows_core::HSTRING> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Uri)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| core::mem::transmute(result__))
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2WebResourceRequest {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2WebResourceRequest>();
}
unsafe impl windows_core::Interface for CoreWebView2WebResourceRequest {
    type Vtable = <ICoreWebView2WebResourceRequest as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2WebResourceRequest as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2WebResourceRequest {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2WebResourceRequest";
}
unsafe impl Send for CoreWebView2WebResourceRequest {}
unsafe impl Sync for CoreWebView2WebResourceRequest {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CoreWebView2WebResourceRequestSourceKinds(pub u32);
impl CoreWebView2WebResourceRequestSourceKinds {
    pub const None: Self = Self(0);
    pub const Document: Self = Self(1);
    pub const SharedWorker: Self = Self(2);
    pub const ServiceWorker: Self = Self(4);
    pub const All: Self = Self(4294967295);
}
impl windows_core::imp::TypeKind for CoreWebView2WebResourceRequestSourceKinds {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for CoreWebView2WebResourceRequestSourceKinds {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Microsoft.Web.WebView2.Core.CoreWebView2WebResourceRequestSourceKinds;u4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Microsoft.Web.WebView2.Core.CoreWebView2WebResourceRequestSourceKinds",
    );
}
impl CoreWebView2WebResourceRequestSourceKinds {
    pub const fn contains(&self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}
impl core::ops::BitOr for CoreWebView2WebResourceRequestSourceKinds {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl core::ops::BitAnd for CoreWebView2WebResourceRequestSourceKinds {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}
impl core::ops::BitOrAssign for CoreWebView2WebResourceRequestSourceKinds {
    fn bitor_assign(&mut self, other: Self) {
        self.0.bitor_assign(other.0);
    }
}
impl core::ops::BitAndAssign for CoreWebView2WebResourceRequestSourceKinds {
    fn bitand_assign(&mut self, other: Self) {
        self.0.bitand_assign(other.0);
    }
}
impl core::ops::Not for CoreWebView2WebResourceRequestSourceKinds {
    type Output = Self;
    fn not(self) -> Self {
        Self(self.0.not())
    }
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2WebResourceRequestedEventArgs(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2WebResourceRequestedEventArgs,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl CoreWebView2WebResourceRequestedEventArgs {
    pub fn Request(&self) -> windows_core::Result<CoreWebView2WebResourceRequest> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Request)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn SetResponse<P0>(&self, value: P0) -> windows_core::Result<()>
    where
        P0: windows_core::Param<CoreWebView2WebResourceResponse>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).SetResponse)(
                windows_core::Interface::as_raw(self),
                value.param().abi(),
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeType for CoreWebView2WebResourceRequestedEventArgs {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        ICoreWebView2WebResourceRequestedEventArgs,
    >();
}
unsafe impl windows_core::Interface for CoreWebView2WebResourceRequestedEventArgs {
    type Vtable = <ICoreWebView2WebResourceRequestedEventArgs as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2WebResourceRequestedEventArgs as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2WebResourceRequestedEventArgs {
    const NAME: &'static str =
        "Microsoft.Web.WebView2.Core.CoreWebView2WebResourceRequestedEventArgs";
}
unsafe impl Send for CoreWebView2WebResourceRequestedEventArgs {}
unsafe impl Sync for CoreWebView2WebResourceRequestedEventArgs {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreWebView2WebResourceResponse(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    CoreWebView2WebResourceResponse,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl windows_core::RuntimeType for CoreWebView2WebResourceResponse {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, ICoreWebView2WebResourceResponse>();
}
unsafe impl windows_core::Interface for CoreWebView2WebResourceResponse {
    type Vtable = <ICoreWebView2WebResourceResponse as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <ICoreWebView2WebResourceResponse as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for CoreWebView2WebResourceResponse {
    const NAME: &'static str = "Microsoft.Web.WebView2.Core.CoreWebView2WebResourceResponse";
}
unsafe impl Send for CoreWebView2WebResourceResponse {}
unsafe impl Sync for CoreWebView2WebResourceResponse {}
pub struct CryptographicBuffer;
impl CryptographicBuffer {
    pub fn CreateFromByteArray(value: &[u8]) -> windows_core::Result<IBuffer> {
        Self::ICryptographicBufferStatics(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).CreateFromByteArray)(
                windows_core::Interface::as_raw(this),
                value.len().try_into().unwrap(),
                value.as_ptr(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn ICryptographicBufferStatics<
        R,
        F: FnOnce(&ICryptographicBufferStatics) -> windows_core::Result<R>,
    >(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<
            CryptographicBuffer,
            ICryptographicBufferStatics,
        > = windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeName for CryptographicBuffer {
    const NAME: &'static str = "Windows.Security.Cryptography.CryptographicBuffer";
}
windows_core::imp::define_winrt_interface!(
    IBuffer,
    IBuffer_Vtbl,
    0x905a0fe0_bc53_11df_8c49_001e4fc686da,
    b"Windows.Storage.Streams.IBuffer"
);
windows_core::imp::interface_hierarchy!(
    IBuffer,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IBuffer {
    pub fn Capacity(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Capacity)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn Length(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Length)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetLength(&self, value: u32) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetLength)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeName for IBuffer {
    const NAME: &'static str = "Windows.Storage.Streams.IBuffer";
}
pub trait IBuffer_Impl: windows_core::IUnknownImpl {
    fn Capacity(&self) -> windows_core::Result<u32>;
    fn Length(&self) -> windows_core::Result<u32>;
    fn SetLength(&self, value: u32) -> windows_core::Result<()>;
}
impl IBuffer_Vtbl {
    pub const fn new<Identity: IBuffer_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn Capacity<Identity: IBuffer_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            result__: *mut u32,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IBuffer_Impl::Capacity(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn Length<Identity: IBuffer_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            result__: *mut u32,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IBuffer_Impl::Length(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn SetLength<Identity: IBuffer_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            value: u32,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IBuffer_Impl::SetLength(this, value).into()
            }
        }
        Self {
            base__: windows_core::IInspectable_Vtbl::new::<Identity, OFFSET>(),
            Capacity: Capacity::<Identity, OFFSET>,
            Length: Length::<Identity, OFFSET>,
            SetLength: SetLength::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IBuffer as windows_core::Interface>::IID
    }
}
#[repr(C)]
pub struct IBuffer_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Capacity:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> windows_core::HRESULT,
    pub Length:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> windows_core::HRESULT,
    pub SetLength: unsafe extern "system" fn(*mut core::ffi::c_void, u32) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IClosable,
    IClosable_Vtbl,
    0x30d5a829_7fa4_4026_83bb_d75bae4ea99e,
    b"Windows.Foundation.IClosable"
);
windows_core::imp::interface_hierarchy!(
    IClosable,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IClosable {
    pub fn Close(&self) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).Close)(windows_core::Interface::as_raw(self))
                .ok()
        }
    }
}
impl windows_core::RuntimeName for IClosable {
    const NAME: &'static str = "Windows.Foundation.IClosable";
}
pub trait IClosable_Impl: windows_core::IUnknownImpl {
    fn Close(&self) -> windows_core::Result<()>;
}
impl IClosable_Vtbl {
    pub const fn new<Identity: IClosable_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn Close<Identity: IClosable_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IClosable_Impl::Close(this).into()
            }
        }
        Self {
            base__: windows_core::IInspectable_Vtbl::new::<Identity, OFFSET>(),
            Close: Close::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IClosable as windows_core::Interface>::IID
    }
}
#[repr(C)]
pub struct IClosable_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Close: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2,
    ICoreWebView2_Vtbl,
    0x3a3f559a_e5e9_5338_bb67_4eb0504a4f14,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2"
);
#[repr(C)]
pub struct ICoreWebView2_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Settings: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Source: usize,
    pub BrowserProcessId:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> windows_core::HRESULT,
    CanGoBack: usize,
    CanGoForward: usize,
    DocumentTitle: usize,
    ContainsFullScreenElement: usize,
    pub NavigationStarting: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveNavigationStarting:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    ContentLoading: usize,
    RemoveContentLoading: usize,
    SourceChanged: usize,
    RemoveSourceChanged: usize,
    HistoryChanged: usize,
    RemoveHistoryChanged: usize,
    pub NavigationCompleted: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveNavigationCompleted:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    pub FrameNavigationStarting: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveFrameNavigationStarting:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    FrameNavigationCompleted: usize,
    RemoveFrameNavigationCompleted: usize,
    ScriptDialogOpening: usize,
    RemoveScriptDialogOpening: usize,
    pub PermissionRequested: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemovePermissionRequested:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    pub ProcessFailed: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveProcessFailed:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    WebMessageReceived: usize,
    RemoveWebMessageReceived: usize,
    pub NewWindowRequested: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveNewWindowRequested:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    DocumentTitleChanged: usize,
    RemoveDocumentTitleChanged: usize,
    ContainsFullScreenElementChanged: usize,
    RemoveContainsFullScreenElementChanged: usize,
    pub WebResourceRequested: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveWebResourceRequested:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
    WindowCloseRequested: usize,
    RemoveWindowCloseRequested: usize,
    pub Navigate: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2DownloadStartingEventArgs,
    ICoreWebView2DownloadStartingEventArgs_Vtbl,
    0x45d982ba_9256_5b35_b023_26a438599110,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2DownloadStartingEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2DownloadStartingEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    DownloadOperation: usize,
    Cancel: usize,
    pub SetCancel: unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Environment,
    ICoreWebView2Environment_Vtbl,
    0xd8cc7831_b783_556b_b9ce_899c1e95d585,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Environment"
);
#[repr(C)]
pub struct ICoreWebView2Environment_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    BrowserVersionString: usize,
    NewBrowserVersionAvailable: usize,
    RemoveNewBrowserVersionAvailable: usize,
    CreateCoreWebView2ControllerAsync: usize,
    pub CreateWebResourceResponse: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        i32,
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Environment6,
    ICoreWebView2Environment6_Vtbl,
    0x965d538f_5958_5d98_8972_f622021df402,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Environment6"
);
#[repr(C)]
pub struct ICoreWebView2Environment6_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub CreatePrintSettings: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2LaunchingExternalUriSchemeEventArgs,
    ICoreWebView2LaunchingExternalUriSchemeEventArgs_Vtbl,
    0x6ab44f8d_ec6a_56a1_ae3c_9c55dff6cbc6,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2LaunchingExternalUriSchemeEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2LaunchingExternalUriSchemeEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Uri: usize,
    InitiatingOrigin: usize,
    IsUserInitiated: usize,
    Cancel: usize,
    pub SetCancel: unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2NavigationCompletedEventArgs,
    ICoreWebView2NavigationCompletedEventArgs_Vtbl,
    0x4865e238_036a_5664_95a3_447ec44cf498,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2NavigationCompletedEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2NavigationCompletedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub IsSuccess:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut bool) -> windows_core::HRESULT,
    pub WebErrorStatus: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut CoreWebView2WebErrorStatus,
    ) -> windows_core::HRESULT,
    pub NavigationId:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2NavigationStartingEventArgs,
    ICoreWebView2NavigationStartingEventArgs_Vtbl,
    0x548d23d3_fea3_5616_bd05_ae08066c86d3,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2NavigationStartingEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2NavigationStartingEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Uri: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    IsUserInitiated: usize,
    IsRedirected: usize,
    RequestHeaders: usize,
    Cancel: usize,
    pub SetCancel: unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    pub NavigationId:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2NewWindowRequestedEventArgs,
    ICoreWebView2NewWindowRequestedEventArgs_Vtbl,
    0xe6e013ba_aec8_532e_9ac9_1590af7b25ec,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2NewWindowRequestedEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2NewWindowRequestedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Uri: usize,
    NewWindow: usize,
    SetNewWindow: usize,
    Handled: usize,
    pub SetHandled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2PermissionRequestedEventArgs_Vtbl,
    0x118bdd9b_cef1_5910_929e_c1a321328239,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2PermissionRequestedEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2PermissionRequestedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Uri: usize,
    PermissionKind: usize,
    IsUserInitiated: usize,
    State: usize,
    pub SetState: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        CoreWebView2PermissionState,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2PrintSettings,
    ICoreWebView2PrintSettings_Vtbl,
    0x9c75c8c0_ef3d_58a8_9a8c_18eed9fd0f16,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2PrintSettings"
);
#[repr(C)]
pub struct ICoreWebView2PrintSettings_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Orientation: usize,
    pub SetOrientation: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        CoreWebView2PrintOrientation,
    ) -> windows_core::HRESULT,
    ScaleFactor: usize,
    pub SetScaleFactor:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    PageWidth: usize,
    pub SetPageWidth:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    PageHeight: usize,
    pub SetPageHeight:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    MarginTop: usize,
    pub SetMarginTop:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    MarginBottom: usize,
    pub SetMarginBottom:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    MarginLeft: usize,
    pub SetMarginLeft:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    MarginRight: usize,
    pub SetMarginRight:
        unsafe extern "system" fn(*mut core::ffi::c_void, f64) -> windows_core::HRESULT,
    ShouldPrintBackgrounds: usize,
    pub SetShouldPrintBackgrounds:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    ShouldPrintSelectionOnly: usize,
    SetShouldPrintSelectionOnly: usize,
    ShouldPrintHeaderAndFooter: usize,
    pub SetShouldPrintHeaderAndFooter:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2PrintSettings2,
    ICoreWebView2PrintSettings2_Vtbl,
    0xd2a97895_ca6e_57fc_905d_c6f77a081768,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2PrintSettings2"
);
#[repr(C)]
pub struct ICoreWebView2PrintSettings2_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    PageRanges: usize,
    pub SetPageRanges: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    PagesPerSide: usize,
    SetPagesPerSide: usize,
    Copies: usize,
    pub SetCopies: unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> windows_core::HRESULT,
    Collation: usize,
    SetCollation: usize,
    ColorMode: usize,
    SetColorMode: usize,
    Duplex: usize,
    SetDuplex: usize,
    MediaSize: usize,
    SetMediaSize: usize,
    PrinterName: usize,
    pub SetPrinterName: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2ProcessFailedEventArgs,
    ICoreWebView2ProcessFailedEventArgs_Vtbl,
    0x25a8f8c9_d944_539d_afa3_24172b48ef47,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2ProcessFailedEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2ProcessFailedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub ProcessFailedKind: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut CoreWebView2ProcessFailedKind,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Settings,
    ICoreWebView2Settings_Vtbl,
    0x003b325e_74cd_52dd_8024_ebb8be38e48e,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Settings"
);
#[repr(C)]
pub struct ICoreWebView2Settings_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    IsScriptEnabled: usize,
    pub SetIsScriptEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    IsWebMessageEnabled: usize,
    pub SetIsWebMessageEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    AreDefaultScriptDialogsEnabled: usize,
    pub SetAreDefaultScriptDialogsEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    IsStatusBarEnabled: usize,
    pub SetIsStatusBarEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    AreDevToolsEnabled: usize,
    pub SetAreDevToolsEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    AreDefaultContextMenusEnabled: usize,
    pub SetAreDefaultContextMenusEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    AreHostObjectsAllowed: usize,
    pub SetAreHostObjectsAllowed:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    IsZoomControlEnabled: usize,
    SetIsZoomControlEnabled: usize,
    IsBuiltInErrorPageEnabled: usize,
    pub SetIsBuiltInErrorPageEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Settings3,
    ICoreWebView2Settings3_Vtbl,
    0x52200f01_5309_5b2e_a03c_3d2677591940,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Settings3"
);
#[repr(C)]
pub struct ICoreWebView2Settings3_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    AreBrowserAcceleratorKeysEnabled: usize,
    pub SetAreBrowserAcceleratorKeysEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Settings4,
    ICoreWebView2Settings4_Vtbl,
    0xd6a955f0_daef_5a6a_a6f6_c72f0ede7620,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Settings4"
);
#[repr(C)]
pub struct ICoreWebView2Settings4_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    IsPasswordAutosaveEnabled: usize,
    pub SetIsPasswordAutosaveEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
    IsGeneralAutofillEnabled: usize,
    pub SetIsGeneralAutofillEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Settings6,
    ICoreWebView2Settings6_Vtbl,
    0x3fe4ae85_0540_5bf1_b4d9_99ec57aa64f5,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Settings6"
);
#[repr(C)]
pub struct ICoreWebView2Settings6_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    IsSwipeNavigationEnabled: usize,
    pub SetIsSwipeNavigationEnabled:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2Settings8,
    ICoreWebView2Settings8_Vtbl,
    0x956f1a8f_3198_5577_b250_7d91d17f7eed,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2Settings8"
);
#[repr(C)]
pub struct ICoreWebView2Settings8_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    IsReputationCheckingRequired: usize,
    pub SetIsReputationCheckingRequired:
        unsafe extern "system" fn(*mut core::ffi::c_void, bool) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2WebResourceRequest,
    ICoreWebView2WebResourceRequest_Vtbl,
    0x5c742259_67d2_5df2_8382_0f201b4d7197,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2WebResourceRequest"
);
#[repr(C)]
pub struct ICoreWebView2WebResourceRequest_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Uri: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2WebResourceRequestedEventArgs,
    ICoreWebView2WebResourceRequestedEventArgs_Vtbl,
    0x577f1fc4_c943_54a9_9700_bd469b48bd41,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2WebResourceRequestedEventArgs"
);
#[repr(C)]
pub struct ICoreWebView2WebResourceRequestedEventArgs_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Request: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    Response: usize,
    pub SetResponse: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2WebResourceResponse,
    ICoreWebView2WebResourceResponse_Vtbl,
    0x14621923_e485_5f44_8f5d_bd4243bc398f,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2WebResourceResponse"
);
#[repr(C)]
pub struct ICoreWebView2WebResourceResponse_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2_16,
    ICoreWebView2_16_Vtbl,
    0x61d0a57c_6c4f_50ff_a137_314b0099a2b8,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2_16"
);
#[repr(C)]
pub struct ICoreWebView2_16_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub PrintAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    ShowPrintUI: usize,
    pub PrintToPdfStreamAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2_18,
    ICoreWebView2_18_Vtbl,
    0x94f52e61_9d75_5a81_acd3_830ff29ce6f7,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2_18"
);
#[repr(C)]
pub struct ICoreWebView2_18_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub LaunchingExternalUriScheme: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveLaunchingExternalUriScheme:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2_2,
    ICoreWebView2_2_Vtbl,
    0x578cb133_2873_5408_bd9e_389bbe9fa7fa,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2_2"
);
#[repr(C)]
pub struct ICoreWebView2_2_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    CookieManager: usize,
    pub Environment: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2_4,
    ICoreWebView2_4_Vtbl,
    0x4ac595ce_1502_5775_b2c8_22c11a369c25,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2_4"
);
#[repr(C)]
pub struct ICoreWebView2_4_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    FrameCreated: usize,
    RemoveFrameCreated: usize,
    pub DownloadStarting: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut i64,
    ) -> windows_core::HRESULT,
    pub RemoveDownloadStarting:
        unsafe extern "system" fn(*mut core::ffi::c_void, i64) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICoreWebView2_Manual,
    ICoreWebView2_Manual_Vtbl,
    0x2d988546_9962_516b_be53_859fb0f50179,
    b"Microsoft.Web.WebView2.Core.ICoreWebView2_Manual"
);
#[repr(C)]
pub struct ICoreWebView2_Manual_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub AddWebResourceRequestedFilter: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        CoreWebView2WebResourceContext,
        CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::HRESULT,
    pub RemoveWebResourceRequestedFilter: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        CoreWebView2WebResourceContext,
        CoreWebView2WebResourceRequestSourceKinds,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ICryptographicBufferStatics,
    ICryptographicBufferStatics_Vtbl,
    0x320b7e22_3cb0_4cdf_8663_1d28910065eb,
    b"Windows.Security.Cryptography.ICryptographicBufferStatics"
);
#[repr(C)]
pub struct ICryptographicBufferStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Compare: usize,
    GenerateRandom: usize,
    GenerateRandomNumber: usize,
    pub CreateFromByteArray: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        u32,
        *const u8,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IInputStream,
    IInputStream_Vtbl,
    0x905a0fe2_bc53_11df_8c49_001e4fc686da,
    b"Windows.Storage.Streams.IInputStream"
);
windows_core::imp::interface_hierarchy!(
    IInputStream,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IInputStream {
    pub fn ReadAsync<P0>(
        &self,
        buffer: P0,
        count: u32,
        options: InputStreamOptions,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<IBuffer, u32>>
    where
        P0: windows_core::Param<IBuffer>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).ReadAsync)(
                windows_core::Interface::as_raw(self),
                buffer.param().abi(),
                count,
                options,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
impl windows_core::RuntimeName for IInputStream {
    const NAME: &'static str = "Windows.Storage.Streams.IInputStream";
}
pub trait IInputStream_Impl: IClosable_Impl {
    fn ReadAsync(
        &self,
        buffer: windows_core::Ref<IBuffer>,
        count: u32,
        options: InputStreamOptions,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<IBuffer, u32>>;
}
impl IInputStream_Vtbl {
    pub const fn new<Identity: IInputStream_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn ReadAsync<Identity: IInputStream_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            buffer: *mut core::ffi::c_void,
            count: u32,
            options: InputStreamOptions,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IInputStream_Impl::ReadAsync(
                    this,
                    core::mem::transmute_copy(&buffer),
                    count,
                    options,
                ) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        Self {
            base__: windows_core::IInspectable_Vtbl::new::<Identity, OFFSET>(),
            ReadAsync: ReadAsync::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IInputStream as windows_core::Interface>::IID
    }
}
#[repr(C)]
pub struct IInputStream_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub ReadAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        u32,
        InputStreamOptions,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IOutputStream,
    IOutputStream_Vtbl,
    0x905a0fe6_bc53_11df_8c49_001e4fc686da,
    b"Windows.Storage.Streams.IOutputStream"
);
windows_core::imp::interface_hierarchy!(
    IOutputStream,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IOutputStream {
    pub fn WriteAsync<P0>(
        &self,
        buffer: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<u32, u32>>
    where
        P0: windows_core::Param<IBuffer>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).WriteAsync)(
                windows_core::Interface::as_raw(self),
                buffer.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn FlushAsync(&self) -> windows_core::Result<windows_future::IAsyncOperation<bool>> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).FlushAsync)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
}
impl windows_core::RuntimeName for IOutputStream {
    const NAME: &'static str = "Windows.Storage.Streams.IOutputStream";
}
pub trait IOutputStream_Impl: IClosable_Impl {
    fn WriteAsync(
        &self,
        buffer: windows_core::Ref<IBuffer>,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<u32, u32>>;
    fn FlushAsync(&self) -> windows_core::Result<windows_future::IAsyncOperation<bool>>;
}
impl IOutputStream_Vtbl {
    pub const fn new<Identity: IOutputStream_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn WriteAsync<Identity: IOutputStream_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            buffer: *mut core::ffi::c_void,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IOutputStream_Impl::WriteAsync(this, core::mem::transmute_copy(&buffer)) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn FlushAsync<Identity: IOutputStream_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IOutputStream_Impl::FlushAsync(this) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        Self {
            base__: windows_core::IInspectable_Vtbl::new::<Identity, OFFSET>(),
            WriteAsync: WriteAsync::<Identity, OFFSET>,
            FlushAsync: FlushAsync::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IOutputStream as windows_core::Interface>::IID
    }
}
#[repr(C)]
pub struct IOutputStream_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub WriteAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub FlushAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IPdfDocument,
    IPdfDocument_Vtbl,
    0xac7ebedd_80fa_4089_846e_81b77ff5a86c,
    b"Windows.Data.Pdf.IPdfDocument"
);
#[repr(C)]
pub struct IPdfDocument_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    GetPage: usize,
    pub PageCount:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IPdfDocumentStatics,
    IPdfDocumentStatics_Vtbl,
    0x433a0b5f_c007_4788_90f2_08143d922599,
    b"Windows.Data.Pdf.IPdfDocumentStatics"
);
#[repr(C)]
pub struct IPdfDocumentStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    LoadFromFileAsync: usize,
    LoadFromFileWithPasswordAsync: usize,
    pub LoadFromStreamAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IRandomAccessStream,
    IRandomAccessStream_Vtbl,
    0x905a0fe1_bc53_11df_8c49_001e4fc686da,
    b"Windows.Storage.Streams.IRandomAccessStream"
);
windows_core::imp::interface_hierarchy!(
    IRandomAccessStream,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IRandomAccessStream {
    pub fn Size(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Size)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetSize(&self, value: u64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetSize)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn GetInputStreamAt(&self, position: u64) -> windows_core::Result<IInputStream> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetInputStreamAt)(
                windows_core::Interface::as_raw(self),
                position,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn GetOutputStreamAt(&self, position: u64) -> windows_core::Result<IOutputStream> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetOutputStreamAt)(
                windows_core::Interface::as_raw(self),
                position,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn Position(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Position)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn Seek(&self, position: u64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).Seek)(
                windows_core::Interface::as_raw(self),
                position,
            )
            .ok()
        }
    }
    pub fn CloneStream(&self) -> windows_core::Result<Self> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CloneStream)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn CanRead(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CanRead)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn CanWrite(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CanWrite)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeName for IRandomAccessStream {
    const NAME: &'static str = "Windows.Storage.Streams.IRandomAccessStream";
}
pub trait IRandomAccessStream_Impl:
    IClosable_Impl + IInputStream_Impl + IOutputStream_Impl
{
    fn Size(&self) -> windows_core::Result<u64>;
    fn SetSize(&self, value: u64) -> windows_core::Result<()>;
    fn GetInputStreamAt(&self, position: u64) -> windows_core::Result<IInputStream>;
    fn GetOutputStreamAt(&self, position: u64) -> windows_core::Result<IOutputStream>;
    fn Position(&self) -> windows_core::Result<u64>;
    fn Seek(&self, position: u64) -> windows_core::Result<()>;
    fn CloneStream(&self) -> windows_core::Result<IRandomAccessStream>;
    fn CanRead(&self) -> windows_core::Result<bool>;
    fn CanWrite(&self) -> windows_core::Result<bool>;
}
impl IRandomAccessStream_Vtbl {
    pub const fn new<Identity: IRandomAccessStream_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn Size<Identity: IRandomAccessStream_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            result__: *mut u64,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::Size(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn SetSize<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            value: u64,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IRandomAccessStream_Impl::SetSize(this, value).into()
            }
        }
        unsafe extern "system" fn GetInputStreamAt<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            position: u64,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::GetInputStreamAt(this, position) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn GetOutputStreamAt<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            position: u64,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::GetOutputStreamAt(this, position) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn Position<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            result__: *mut u64,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::Position(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn Seek<Identity: IRandomAccessStream_Impl, const OFFSET: isize>(
            this: *mut core::ffi::c_void,
            position: u64,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                IRandomAccessStream_Impl::Seek(this, position).into()
            }
        }
        unsafe extern "system" fn CloneStream<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            result__: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::CloneStream(this) {
                    Ok(ok__) => {
                        core::ptr::write(result__.cast(), ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn CanRead<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            result__: *mut bool,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::CanRead(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        unsafe extern "system" fn CanWrite<
            Identity: IRandomAccessStream_Impl,
            const OFFSET: isize,
        >(
            this: *mut core::ffi::c_void,
            result__: *mut bool,
        ) -> windows_core::HRESULT {
            unsafe {
                let this: &Identity =
                    &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                match IRandomAccessStream_Impl::CanWrite(this) {
                    Ok(ok__) => {
                        result__.write(ok__);
                        windows_core::HRESULT(0)
                    }
                    Err(err) => {
                        result__.write_bytes(0, 1);
                        err.into()
                    }
                }
            }
        }
        Self {
            base__: windows_core::IInspectable_Vtbl::new::<Identity, OFFSET>(),
            Size: Size::<Identity, OFFSET>,
            SetSize: SetSize::<Identity, OFFSET>,
            GetInputStreamAt: GetInputStreamAt::<Identity, OFFSET>,
            GetOutputStreamAt: GetOutputStreamAt::<Identity, OFFSET>,
            Position: Position::<Identity, OFFSET>,
            Seek: Seek::<Identity, OFFSET>,
            CloneStream: CloneStream::<Identity, OFFSET>,
            CanRead: CanRead::<Identity, OFFSET>,
            CanWrite: CanWrite::<Identity, OFFSET>,
        }
    }
    pub fn matches(iid: &windows_core::GUID) -> bool {
        iid == &<IRandomAccessStream as windows_core::Interface>::IID
    }
}
#[repr(C)]
pub struct IRandomAccessStream_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub Size: unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64) -> windows_core::HRESULT,
    pub SetSize: unsafe extern "system" fn(*mut core::ffi::c_void, u64) -> windows_core::HRESULT,
    pub GetInputStreamAt: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        u64,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub GetOutputStreamAt: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        u64,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub Position:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64) -> windows_core::HRESULT,
    pub Seek: unsafe extern "system" fn(*mut core::ffi::c_void, u64) -> windows_core::HRESULT,
    pub CloneStream: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    pub CanRead:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut bool) -> windows_core::HRESULT,
    pub CanWrite:
        unsafe extern "system" fn(*mut core::ffi::c_void, *mut bool) -> windows_core::HRESULT,
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InMemoryRandomAccessStream(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    InMemoryRandomAccessStream,
    windows_core::IUnknown,
    windows_core::IInspectable,
    IRandomAccessStream
);
windows_core::imp::required_hierarchy!(
    InMemoryRandomAccessStream,
    IClosable,
    IInputStream,
    IOutputStream
);
impl InMemoryRandomAccessStream {
    pub fn new() -> windows_core::Result<Self> {
        Self::IActivationFactory(|f| f.ActivateInstance::<Self>())
    }
    fn IActivationFactory<
        R,
        F: FnOnce(&windows_core::imp::IGenericFactory) -> windows_core::Result<R>,
    >(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<
            InMemoryRandomAccessStream,
            windows_core::imp::IGenericFactory,
        > = windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
    pub fn Close(&self) -> windows_core::Result<()> {
        let this = &windows_core::Interface::cast::<IClosable>(self)?;
        unsafe {
            (windows_core::Interface::vtable(this).Close)(windows_core::Interface::as_raw(this))
                .ok()
        }
    }
    pub fn ReadAsync<P0>(
        &self,
        buffer: P0,
        count: u32,
        options: InputStreamOptions,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<IBuffer, u32>>
    where
        P0: windows_core::Param<IBuffer>,
    {
        let this = &windows_core::Interface::cast::<IInputStream>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).ReadAsync)(
                windows_core::Interface::as_raw(this),
                buffer.param().abi(),
                count,
                options,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn WriteAsync<P0>(
        &self,
        buffer: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperationWithProgress<u32, u32>>
    where
        P0: windows_core::Param<IBuffer>,
    {
        let this = &windows_core::Interface::cast::<IOutputStream>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).WriteAsync)(
                windows_core::Interface::as_raw(this),
                buffer.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn FlushAsync(&self) -> windows_core::Result<windows_future::IAsyncOperation<bool>> {
        let this = &windows_core::Interface::cast::<IOutputStream>(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).FlushAsync)(
                windows_core::Interface::as_raw(this),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn Size(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Size)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn SetSize(&self, value: u64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).SetSize)(
                windows_core::Interface::as_raw(self),
                value,
            )
            .ok()
        }
    }
    pub fn GetInputStreamAt(&self, position: u64) -> windows_core::Result<IInputStream> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetInputStreamAt)(
                windows_core::Interface::as_raw(self),
                position,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn GetOutputStreamAt(&self, position: u64) -> windows_core::Result<IOutputStream> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetOutputStreamAt)(
                windows_core::Interface::as_raw(self),
                position,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn Position(&self) -> windows_core::Result<u64> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Position)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn Seek(&self, position: u64) -> windows_core::Result<()> {
        unsafe {
            (windows_core::Interface::vtable(self).Seek)(
                windows_core::Interface::as_raw(self),
                position,
            )
            .ok()
        }
    }
    pub fn CloneStream(&self) -> windows_core::Result<IRandomAccessStream> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CloneStream)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn CanRead(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CanRead)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn CanWrite(&self) -> windows_core::Result<bool> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).CanWrite)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeType for InMemoryRandomAccessStream {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IRandomAccessStream>();
}
unsafe impl windows_core::Interface for InMemoryRandomAccessStream {
    type Vtable = <IRandomAccessStream as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IRandomAccessStream as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for InMemoryRandomAccessStream {
    const NAME: &'static str = "Windows.Storage.Streams.InMemoryRandomAccessStream";
}
unsafe impl Send for InMemoryRandomAccessStream {}
unsafe impl Sync for InMemoryRandomAccessStream {}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InputStreamOptions(pub u32);
impl InputStreamOptions {
    pub const None: Self = Self(0);
    pub const Partial: Self = Self(1);
    pub const ReadAhead: Self = Self(2);
}
impl windows_core::imp::TypeKind for InputStreamOptions {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for InputStreamOptions {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Windows.Storage.Streams.InputStreamOptions;u4)",
    );
    const NAME: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::from_slice(b"Windows.Storage.Streams.InputStreamOptions");
}
impl InputStreamOptions {
    pub const fn contains(&self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}
impl core::ops::BitOr for InputStreamOptions {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
impl core::ops::BitAnd for InputStreamOptions {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}
impl core::ops::BitOrAssign for InputStreamOptions {
    fn bitor_assign(&mut self, other: Self) {
        self.0.bitor_assign(other.0);
    }
}
impl core::ops::BitAndAssign for InputStreamOptions {
    fn bitand_assign(&mut self, other: Self) {
        self.0.bitand_assign(other.0);
    }
}
impl core::ops::Not for InputStreamOptions {
    type Output = Self;
    fn not(self) -> Self {
        Self(self.0.not())
    }
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdfDocument(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    PdfDocument,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl PdfDocument {
    pub fn PageCount(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).PageCount)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn LoadFromStreamAsync<P0>(
        inputstream: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperation<Self>>
    where
        P0: windows_core::Param<IRandomAccessStream>,
    {
        Self::IPdfDocumentStatics(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).LoadFromStreamAsync)(
                windows_core::Interface::as_raw(this),
                inputstream.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn IPdfDocumentStatics<R, F: FnOnce(&IPdfDocumentStatics) -> windows_core::Result<R>>(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<PdfDocument, IPdfDocumentStatics> =
            windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeType for PdfDocument {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IPdfDocument>();
}
unsafe impl windows_core::Interface for PdfDocument {
    type Vtable = <IPdfDocument as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IPdfDocument as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for PdfDocument {
    const NAME: &'static str = "Windows.Data.Pdf.PdfDocument";
}
unsafe impl Send for PdfDocument {}
unsafe impl Sync for PdfDocument {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedEventHandler<TSender, TResult>(
    windows_core::IUnknown,
    core::marker::PhantomData<TSender>,
    core::marker::PhantomData<TResult>,
)
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static;
unsafe impl<
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
> windows_core::Interface for TypedEventHandler<TSender, TResult>
{
    type Vtable = TypedEventHandler_Vtbl<TSender, TResult>;
    const IID: windows_core::GUID =
        windows_core::GUID::from_signature(<Self as windows_core::RuntimeType>::SIGNATURE);
}
impl<TSender: windows_core::RuntimeType + 'static, TResult: windows_core::RuntimeType + 'static>
    windows_core::RuntimeType for TypedEventHandler<TSender, TResult>
{
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
        .push_slice(b"pinterface({9de1c534-6ae1-11e0-84e1-18a905bcc53f}")
        .push_slice(b";")
        .push_other(TSender::SIGNATURE)
        .push_slice(b";")
        .push_other(TResult::SIGNATURE)
        .push_slice(b")");
}
impl<TSender: windows_core::RuntimeType + 'static, TResult: windows_core::RuntimeType + 'static>
    TypedEventHandler<TSender, TResult>
{
    pub fn new<
        F: Fn(windows_core::Ref<TSender>, windows_core::Ref<TResult>) -> windows_core::Result<()>
            + Send
            + Sync
            + 'static,
    >(
        invoke: F,
    ) -> Self {
        let com = windows_core::imp::DelegateBox::<Self, F>::new(
            &TypedEventHandlerBox::<TSender, TResult, F>::VTABLE,
            invoke,
        );
        unsafe { core::mem::transmute(windows_core::imp::box_new(com)) }
    }
    pub fn Invoke<P0, P1>(&self, sender: P0, args: P1) -> windows_core::Result<()>
    where
        P0: windows_core::Param<TSender>,
        P1: windows_core::Param<TResult>,
    {
        unsafe {
            (windows_core::Interface::vtable(self).Invoke)(
                windows_core::Interface::as_raw(self),
                sender.param().abi(),
                args.param().abi(),
            )
            .ok()
        }
    }
}
#[repr(C)]
pub struct TypedEventHandler_Vtbl<TSender, TResult>
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
{
    base__: windows_core::IUnknown_Vtbl,
    Invoke: unsafe extern "system" fn(
        this: *mut core::ffi::c_void,
        sender: windows_core::imp::AbiType<TSender>,
        args: windows_core::imp::AbiType<TResult>,
    ) -> windows_core::HRESULT,
    TSender: core::marker::PhantomData<TSender>,
    TResult: core::marker::PhantomData<TResult>,
}
struct TypedEventHandlerBox<
    TSender,
    TResult,
    F: Fn(windows_core::Ref<TSender>, windows_core::Ref<TResult>) -> windows_core::Result<()>
        + Send
        + Sync
        + 'static,
>(core::marker::PhantomData<(TSender, TResult, fn() -> F)>)
where
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static;
impl<
    TSender: windows_core::RuntimeType + 'static,
    TResult: windows_core::RuntimeType + 'static,
    F: Fn(windows_core::Ref<TSender>, windows_core::Ref<TResult>) -> windows_core::Result<()>
        + Send
        + Sync
        + 'static,
> TypedEventHandlerBox<TSender, TResult, F>
{
    const VTABLE : TypedEventHandler_Vtbl < TSender , TResult , > = TypedEventHandler_Vtbl::< TSender , TResult , > { base__ : windows_core::IUnknown_Vtbl { QueryInterface : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::QueryInterface , AddRef : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::AddRef , Release : windows_core::imp::DelegateBox::< TypedEventHandler < TSender , TResult > , F >::Release , } , Invoke : Self::Invoke , TSender : core::marker::PhantomData::< TSender > , TResult : core::marker::PhantomData::< TResult > } ;
    unsafe extern "system" fn Invoke(
        this: *mut core::ffi::c_void,
        sender: windows_core::imp::AbiType<TSender>,
        args: windows_core::imp::AbiType<TResult>,
    ) -> windows_core::HRESULT {
        unsafe {
            let this = &*(this as *mut *mut core::ffi::c_void
                as *mut windows_core::imp::DelegateBox<TypedEventHandler<TSender, TResult>, F>);
            (this.invoke)(
                core::mem::transmute_copy(&sender),
                core::mem::transmute_copy(&args),
            )
            .into()
        }
    }
}
