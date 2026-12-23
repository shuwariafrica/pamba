#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInformation(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    DeviceInformation,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl DeviceInformation {
    pub fn Name(&self) -> windows_core::Result<windows_core::HSTRING> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Name)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| core::mem::transmute(result__))
        }
    }
    pub fn Properties(
        &self,
    ) -> windows_core::Result<
        windows_collections::IMapView<windows_core::HSTRING, windows_core::IInspectable>,
    > {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Properties)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn CreateFromIdAsyncWithKindAndAdditionalProperties<P1>(
        deviceid: &windows_core::HSTRING,
        additionalproperties: P1,
        kind: DeviceInformationKind,
    ) -> windows_core::Result<windows_future::IAsyncOperation<Self>>
    where
        P1: windows_core::Param<windows_collections::IIterable<windows_core::HSTRING>>,
    {
        Self::IDeviceInformationStatics2(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable (this) . CreateFromIdAsyncWithKindAndAdditionalProperties) (windows_core::Interface::as_raw (this) , core::mem::transmute_copy (deviceid) , additionalproperties . param () . abi () , kind , & mut result__) . and_then (|| windows_core::imp::from_abi (result__))
        })
    }
    pub fn FindAllAsyncWithKindAqsFilterAndAdditionalProperties<P1>(
        aqsfilter: &windows_core::HSTRING,
        additionalproperties: P1,
        kind: DeviceInformationKind,
    ) -> windows_core::Result<windows_future::IAsyncOperation<DeviceInformationCollection>>
    where
        P1: windows_core::Param<windows_collections::IIterable<windows_core::HSTRING>>,
    {
        Self::IDeviceInformationStatics2(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this)
                .FindAllAsyncWithKindAqsFilterAndAdditionalProperties)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(aqsfilter),
                additionalproperties.param().abi(),
                kind,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn IDeviceInformationStatics2<
        R,
        F: FnOnce(&IDeviceInformationStatics2) -> windows_core::Result<R>,
    >(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<
            DeviceInformation,
            IDeviceInformationStatics2,
        > = windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeType for DeviceInformation {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IDeviceInformation>();
}
unsafe impl windows_core::Interface for DeviceInformation {
    type Vtable = <IDeviceInformation as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IDeviceInformation as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for DeviceInformation {
    const NAME: &'static str = "Windows.Devices.Enumeration.DeviceInformation";
}
unsafe impl Send for DeviceInformation {}
unsafe impl Sync for DeviceInformation {}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInformationCollection(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(
    DeviceInformationCollection,
    windows_core::IUnknown,
    windows_core::IInspectable,
    windows_collections::IVectorView<DeviceInformation>
);
windows_core::imp::required_hierarchy!(
    DeviceInformationCollection,
    windows_collections::IIterable<DeviceInformation>
);
impl DeviceInformationCollection {
    pub fn First(&self) -> windows_core::Result<windows_collections::IIterator<DeviceInformation>> {
        let this = &windows_core::Interface::cast::<
            windows_collections::IIterable<DeviceInformation>,
        >(self)?;
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).First)(
                windows_core::Interface::as_raw(this),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn GetAt(&self, index: u32) -> windows_core::Result<DeviceInformation> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetAt)(
                windows_core::Interface::as_raw(self),
                index,
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        }
    }
    pub fn Size(&self) -> windows_core::Result<u32> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).Size)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn IndexOf<P0>(&self, value: P0, index: &mut u32) -> windows_core::Result<bool>
    where
        P0: windows_core::Param<DeviceInformation>,
    {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).IndexOf)(
                windows_core::Interface::as_raw(self),
                value.param().abi(),
                index,
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn GetMany(
        &self,
        startindex: u32,
        items: &mut [Option<DeviceInformation>],
    ) -> windows_core::Result<u32> {
        if core::mem::needs_drop::<Option<DeviceInformation>>() {
            items.fill_with(|| unsafe { core::mem::zeroed() });
        }
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetMany)(
                windows_core::Interface::as_raw(self),
                startindex,
                items.len().try_into().unwrap(),
                core::mem::transmute_copy(&items),
                &mut result__,
            )
            .map(|| result__)
        }
    }
}
impl windows_core::RuntimeType for DeviceInformationCollection {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::for_class::<
        Self,
        windows_collections::IVectorView<DeviceInformation>,
    >();
}
unsafe impl windows_core::Interface for DeviceInformationCollection {
    type Vtable =
        <windows_collections::IVectorView<DeviceInformation> as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID =
        <windows_collections::IVectorView<DeviceInformation> as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for DeviceInformationCollection {
    const NAME: &'static str = "Windows.Devices.Enumeration.DeviceInformationCollection";
}
unsafe impl Send for DeviceInformationCollection {}
unsafe impl Sync for DeviceInformationCollection {}
impl IntoIterator for DeviceInformationCollection {
    type Item = DeviceInformation;
    type IntoIter = windows_collections::BufferedIterator<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        IntoIterator::into_iter(&self)
    }
}
impl IntoIterator for &DeviceInformationCollection {
    type Item = DeviceInformation;
    type IntoIter = windows_collections::BufferedIterator<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        windows_collections::BufferedIterator::new(self.First().unwrap())
    }
}
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DeviceInformationKind(pub i32);
impl DeviceInformationKind {
    pub const Unknown: Self = Self(0);
    pub const DeviceInterface: Self = Self(1);
    pub const DeviceContainer: Self = Self(2);
    pub const Device: Self = Self(3);
    pub const DeviceInterfaceClass: Self = Self(4);
    pub const AssociationEndpoint: Self = Self(5);
    pub const AssociationEndpointContainer: Self = Self(6);
    pub const AssociationEndpointService: Self = Self(7);
    pub const DevicePanel: Self = Self(8);
    pub const AssociationEndpointProtocol: Self = Self(9);
}
impl windows_core::imp::TypeKind for DeviceInformationKind {
    type TypeKind = windows_core::imp::CopyType;
}
impl windows_core::RuntimeType for DeviceInformationKind {
    const SIGNATURE: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"enum(Windows.Devices.Enumeration.DeviceInformationKind;i4)",
    );
    const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
        b"Windows.Devices.Enumeration.DeviceInformationKind",
    );
}
windows_core::imp::define_winrt_interface!(
    IDeviceInformation,
    IDeviceInformation_Vtbl,
    0xaba0fb95_4398_489d_8e44_e6130927011f,
    b"Windows.Devices.Enumeration.IDeviceInformation"
);
#[repr(C)]
pub struct IDeviceInformation_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Id: usize,
    pub Name: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    IsEnabled: usize,
    IsDefault: usize,
    EnclosureLocation: usize,
    pub Properties: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IDeviceInformationStatics2,
    IDeviceInformationStatics2_Vtbl,
    0x493b4f34_a84f_45fd_9167_15d1cb1bd1f9,
    b"Windows.Devices.Enumeration.IDeviceInformationStatics2"
);
#[repr(C)]
pub struct IDeviceInformationStatics2_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    GetAqsFilterFromDeviceClass: usize,
    pub CreateFromIdAsyncWithKindAndAdditionalProperties:
        unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut core::ffi::c_void,
            *mut core::ffi::c_void,
            DeviceInformationKind,
            *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT,
    pub FindAllAsyncWithKindAqsFilterAndAdditionalProperties:
        unsafe extern "system" fn(
            *mut core::ffi::c_void,
            *mut core::ffi::c_void,
            *mut core::ffi::c_void,
            DeviceInformationKind,
            *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    ILauncherStatics,
    ILauncherStatics_Vtbl,
    0x277151c3_9e3e_42f6_91a4_5dfdeb232451,
    b"Windows.System.ILauncherStatics"
);
#[repr(C)]
pub struct ILauncherStatics_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    LaunchFileAsync: usize,
    LaunchFileWithOptionsAsync: usize,
    pub LaunchUriAsync: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IPropertyValue,
    IPropertyValue_Vtbl,
    0x4bd682dd_7554_40e9_9a9b_82654ede7e62,
    b"Windows.Foundation.IPropertyValue"
);
windows_core::imp::interface_hierarchy!(
    IPropertyValue,
    windows_core::IUnknown,
    windows_core::IInspectable
);
impl IPropertyValue {
    pub fn GetGuid(&self) -> windows_core::Result<windows_core::GUID> {
        unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(self).GetGuid)(
                windows_core::Interface::as_raw(self),
                &mut result__,
            )
            .map(|| result__)
        }
    }
    pub fn GetStringArray(
        &self,
        value: &mut windows_core::Array<windows_core::HSTRING>,
    ) -> windows_core::Result<()> {
        value.clear();
        unsafe {
            (windows_core::Interface::vtable(self).GetStringArray)(
                windows_core::Interface::as_raw(self),
                value.set_abi_len(),
                value as *mut _ as _,
            )
            .ok()
        }
    }
}
impl windows_core::RuntimeName for IPropertyValue {
    const NAME: &'static str = "Windows.Foundation.IPropertyValue";
}
#[repr(C)]
pub struct IPropertyValue_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    Type: usize,
    IsNumericScalar: usize,
    GetUInt8: usize,
    GetInt16: usize,
    GetUInt16: usize,
    GetInt32: usize,
    GetUInt32: usize,
    GetInt64: usize,
    GetUInt64: usize,
    GetSingle: usize,
    GetDouble: usize,
    GetChar16: usize,
    GetBoolean: usize,
    GetString: usize,
    pub GetGuid: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut windows_core::GUID,
    ) -> windows_core::HRESULT,
    GetDateTime: usize,
    GetTimeSpan: usize,
    GetPoint: usize,
    GetSize: usize,
    GetRect: usize,
    GetUInt8Array: usize,
    GetInt16Array: usize,
    GetUInt16Array: usize,
    GetInt32Array: usize,
    GetUInt32Array: usize,
    GetInt64Array: usize,
    GetUInt64Array: usize,
    GetSingleArray: usize,
    GetDoubleArray: usize,
    GetChar16Array: usize,
    GetBooleanArray: usize,
    pub GetStringArray: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut u32,
        *mut *mut windows_core::HSTRING,
    ) -> windows_core::HRESULT,
}
windows_core::imp::define_winrt_interface!(
    IUriRuntimeClass,
    IUriRuntimeClass_Vtbl,
    0x9e365e57_48b2_4160_956f_c7385120bbfc,
    b"Windows.Foundation.IUriRuntimeClass"
);
#[repr(C)]
pub struct IUriRuntimeClass_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
}
windows_core::imp::define_winrt_interface!(
    IUriRuntimeClassFactory,
    IUriRuntimeClassFactory_Vtbl,
    0x44a9796f_723e_4fdf_a218_033e75b0c084,
    b"Windows.Foundation.IUriRuntimeClassFactory"
);
#[repr(C)]
pub struct IUriRuntimeClassFactory_Vtbl {
    pub base__: windows_core::IInspectable_Vtbl,
    pub CreateUri: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
}
pub struct Launcher;
impl Launcher {
    pub fn LaunchUriAsync<P0>(
        uri: P0,
    ) -> windows_core::Result<windows_future::IAsyncOperation<bool>>
    where
        P0: windows_core::Param<Uri>,
    {
        Self::ILauncherStatics(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).LaunchUriAsync)(
                windows_core::Interface::as_raw(this),
                uri.param().abi(),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn ILauncherStatics<R, F: FnOnce(&ILauncherStatics) -> windows_core::Result<R>>(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<Launcher, ILauncherStatics> =
            windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeName for Launcher {
    const NAME: &'static str = "Windows.System.Launcher";
}
#[repr(transparent)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Uri(windows_core::IUnknown);
windows_core::imp::interface_hierarchy!(Uri, windows_core::IUnknown, windows_core::IInspectable);
impl Uri {
    pub fn CreateUri(uri: &windows_core::HSTRING) -> windows_core::Result<Self> {
        Self::IUriRuntimeClassFactory(|this| unsafe {
            let mut result__ = core::mem::zeroed();
            (windows_core::Interface::vtable(this).CreateUri)(
                windows_core::Interface::as_raw(this),
                core::mem::transmute_copy(uri),
                &mut result__,
            )
            .and_then(|| windows_core::imp::from_abi(result__))
        })
    }
    fn IUriRuntimeClassFactory<
        R,
        F: FnOnce(&IUriRuntimeClassFactory) -> windows_core::Result<R>,
    >(
        callback: F,
    ) -> windows_core::Result<R> {
        static SHARED: windows_core::imp::FactoryCache<Uri, IUriRuntimeClassFactory> =
            windows_core::imp::FactoryCache::new();
        SHARED.call(callback)
    }
}
impl windows_core::RuntimeType for Uri {
    const SIGNATURE: windows_core::imp::ConstBuffer =
        windows_core::imp::ConstBuffer::for_class::<Self, IUriRuntimeClass>();
}
unsafe impl windows_core::Interface for Uri {
    type Vtable = <IUriRuntimeClass as windows_core::Interface>::Vtable;
    const IID: windows_core::GUID = <IUriRuntimeClass as windows_core::Interface>::IID;
    const INSPECTABLE: bool = true;
}
impl windows_core::RuntimeName for Uri {
    const NAME: &'static str = "Windows.Foundation.Uri";
}
unsafe impl Send for Uri {}
unsafe impl Sync for Uri {}
