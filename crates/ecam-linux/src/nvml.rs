//! NVIDIA readings through the driver's own library, loaded at run time.

use libc::{RTLD_LOCAL, RTLD_NOW, c_char, c_int, c_uint, c_void};

type Device = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: c_uint,
    memory: c_uint,
}

pub struct Nvml {
    lib: *mut c_void,
    device: Device,
    shutdown: unsafe extern "C" fn() -> c_int,
    utilization: unsafe extern "C" fn(Device, *mut Utilization) -> c_int,
    temperature: unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_int,
    clock: unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_int,
}

// SAFETY: NVML is documented as thread-safe, and the handle is only used by
// the sampler that owns it.
unsafe impl Send for Nvml {}

impl Nvml {
    #[allow(clippy::missing_transmute_annotations)] // The types are on the bindings.
    pub fn open(pci_bus_id: &str) -> Option<Self> {
        let id = std::ffi::CString::new(pci_bus_id).ok()?;
        // SAFETY: the symbols are looked up with the signatures from nvml.h,
        // and the library stays loaded until drop.
        unsafe {
            let lib = libc::dlopen(c"libnvidia-ml.so.1".as_ptr(), RTLD_NOW | RTLD_LOCAL);
            if lib.is_null() {
                return None;
            }
            macro_rules! sym {
                ($name:literal) => {{
                    let p = libc::dlsym(lib, $name.as_ptr());
                    if p.is_null() {
                        libc::dlclose(lib);
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, _>(p)
                }};
            }
            let init: unsafe extern "C" fn() -> c_int = sym!(c"nvmlInit_v2");
            let find: unsafe extern "C" fn(*const c_char, *mut Device) -> c_int = sym!(c"nvmlDeviceGetHandleByPciBusId_v2");
            let mut nvml = Self {
                lib,
                device: std::ptr::null_mut(),
                shutdown: sym!(c"nvmlShutdown"),
                utilization: sym!(c"nvmlDeviceGetUtilizationRates"),
                temperature: sym!(c"nvmlDeviceGetTemperature"),
                clock: sym!(c"nvmlDeviceGetClockInfo"),
            };
            if init() != 0 {
                libc::dlclose(lib);
                std::mem::forget(nvml);
                return None;
            }
            (find(id.as_ptr(), &mut nvml.device) == 0).then_some(nvml)
        }
    }

    pub fn load(&self) -> Option<f32> {
        let mut u = Utilization::default();
        // SAFETY: `device` is valid while NVML is initialised.
        (unsafe { (self.utilization)(self.device, &mut u) } == 0).then_some(u.gpu as f32)
    }

    pub fn temp(&self) -> Option<f32> {
        let mut t = 0;
        // SAFETY: as above; sensor 0 is NVML_TEMPERATURE_GPU.
        (unsafe { (self.temperature)(self.device, 0, &mut t) } == 0).then_some(t as f32)
    }

    pub fn mhz(&self) -> Option<u32> {
        let mut m = 0;
        // SAFETY: as above; clock 0 is NVML_CLOCK_GRAPHICS.
        (unsafe { (self.clock)(self.device, 0, &mut m) } == 0).then_some(m)
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: initialised in `open`, and nothing uses the handle after this.
        unsafe {
            (self.shutdown)();
            libc::dlclose(self.lib);
        }
    }
}
