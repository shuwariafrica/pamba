//! How the computer draws: with a graphics card, or by its processor alone.

/// Whether the computer draws with no graphics card: by its processor alone, as an old computer
/// and a machine in a rack do. What costs little on a card can cost much there, so a program, or
/// the library that draws it, may draw more plainly. False where nothing says, and off Windows.
#[must_use]
pub fn in_software() -> bool {
    #[cfg(windows)]
    {
        windows::in_software().unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod windows {
    //! Each declaration cites Microsoft's `dxgi.h`, whose interfaces are laid out as written here:
    //! a table of calls, `IUnknown`'s three first.

    #![allow(
        unsafe_code,
        reason = "Windows names its graphics adapters through COM alone"
    )]

    use std::ffi::c_void;
    use std::ptr::null_mut;

    /// A GUID as Windows lays one out.
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    /// `IDXGIFactory1`, `dxgi.h`: 770aae78-f26f-4dba-a829-253c83d1b387.
    static FACTORY: Guid = Guid(
        0x770a_ae78,
        0xf26f,
        0x4dba,
        [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    );

    /// `DXGI_ADAPTER_DESC1`, `dxgi.h`.
    #[repr(C)]
    struct Described {
        description: [u16; 128],
        vendor: u32,
        device: u32,
        sub_system: u32,
        revision: u32,
        dedicated_video: usize,
        dedicated_system: usize,
        shared_system: usize,
        luid: [u32; 2],
        flags: u32,
    }

    /// `DXGI_ADAPTER_FLAG_SOFTWARE`.
    const SOFTWARE: u32 = 2;
    /// Microsoft's own adapter that draws by the processor: its vendor and its device.
    const BASIC_RENDER: (u32, u32) = (0x1414, 0x8c);

    /// Where each call stands in its interface's table: `IUnknown::Release`, then
    /// `IDXGIFactory1::EnumAdapters1` after `IDXGIObject`'s four and `IDXGIFactory`'s five, and
    /// `IDXGIAdapter1::GetDesc1` after `IDXGIObject`'s four and `IDXGIAdapter`'s three.
    const RELEASE: usize = 2;
    const ENUM_ADAPTERS_1: usize = 12;
    const GET_DESC_1: usize = 10;

    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type EnumAdapters1 = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type GetDesc1 = unsafe extern "system" fn(*mut c_void, *mut Described) -> i32;

    #[link(name = "dxgi")]
    unsafe extern "system" {
        /// `dxgi.h`: a factory by its interface.
        fn CreateDXGIFactory1(interface: *const Guid, factory: *mut *mut c_void) -> i32;
    }

    /// A COM object's reference, released on drop.
    struct Held(*mut c_void);

    impl Held {
        /// The call at `place` of the object's table.
        ///
        /// # Safety
        ///
        /// `T` is the type of the call that stands at `place` in the interface this holds.
        unsafe fn call<T: Copy>(&self, place: usize) -> T {
            // SAFETY: the object is live while this holds its reference; its first word is its
            // table of calls, which holds `place` by the caller's word.
            unsafe {
                let table = *self.0.cast::<*const *const c_void>();
                std::mem::transmute_copy::<*const c_void, T>(&*table.add(place))
            }
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: `Release` stands third in every interface's table; the reference this
            // holds is let go once.
            unsafe {
                let release: Release = self.call(RELEASE);
                let _ = release(self.0);
            }
        }
    }

    /// Whether the first adapter, which Windows draws the desktop by, draws by the processor.
    /// None where Windows names no factory.
    pub(super) fn in_software() -> Option<bool> {
        let mut factory = null_mut();
        // SAFETY: the interface's identifier and the out-pointer live for the call.
        if unsafe { CreateDXGIFactory1(&raw const FACTORY, &raw mut factory) } < 0
            || factory.is_null()
        {
            return None;
        }
        let factory = Held(factory);
        let mut adapter = null_mut();
        // SAFETY: the factory is live; `EnumAdapters1` stands where its constant says.
        let found = unsafe {
            let enumerate: EnumAdapters1 = factory.call(ENUM_ADAPTERS_1);
            enumerate(factory.0, 0, &raw mut adapter)
        };
        if found < 0 || adapter.is_null() {
            // No adapter at all: nothing but the processor draws.
            return Some(true);
        }
        let adapter = Held(adapter);
        // SAFETY: all zeroes is a described adapter of no name.
        let mut described: Described = unsafe { std::mem::zeroed() };
        // SAFETY: the adapter is live; `GetDesc1` stands where its constant says, and writes
        // one description.
        let read = unsafe {
            let describe: GetDesc1 = adapter.call(GET_DESC_1);
            describe(adapter.0, &raw mut described)
        };
        if read < 0 {
            return None;
        }
        Some(
            described.flags & SOFTWARE != 0 || (described.vendor, described.device) == BASIC_RENDER,
        )
    }
}
