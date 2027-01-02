//! CoreBluetooth passive scanning wrapper implemented with `objc2`.

use crate::settings::DiscoveredDevice;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{define_class, msg_send, DefinedClass, MainThreadOnly};
use objc2_foundation::{
    MainThreadMarker, NSDictionary, NSError, NSNumber, NSObject, NSObjectProtocol, NSString,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct BLECallbackSink {
    pub on_state_change: Option<Box<dyn Fn(i64)>>,
    pub on_devices_update: Option<Box<dyn Fn(Vec<DiscoveredDevice>)>>,
    pub on_rssi: Option<Box<dyn Fn(String, i32)>>,
}

struct DelegateIvars {
    sink: Rc<RefCell<BLECallbackSink>>,
    devices: RefCell<HashMap<String, DiscoveredDevice>>,
    peripherals: RefCell<HashMap<String, Retained<AnyObject>>>,
    is_scanning: RefCell<bool>,
    devices_dirty: RefCell<bool>,
    last_devices_push: RefCell<Option<Instant>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = DelegateIvars]
    #[name = "NKCentralDelegate"]
    struct NKCentralDelegate;

    unsafe impl NSObjectProtocol for NKCentralDelegate {}

    impl NKCentralDelegate {
        #[unsafe(method(centralManagerDidUpdateState:))]
        fn central_manager_did_update_state(&self, central: &AnyObject) {
            let state: i64 = unsafe { msg_send![central, state] };
            if state == 5 {
                // CBManagerStatePoweredOn
                self.start_scan_inner(central);
            } else {
                *self.ivars().is_scanning.borrow_mut() = false;
            }
            if let Some(cb) = self.ivars().on_state_change_ref() {
                cb(state);
            }
        }

        #[unsafe(method(centralManager:didDiscoverPeripheral:advertisementData:RSSI:))]
        fn central_manager_did_discover(
            &self,
            _central: &AnyObject,
            peripheral: &AnyObject,
            advertisement_data: &NSDictionary<NSString, AnyObject>,
            rssi: &NSNumber,
        ) {
            let value = rssi.intValue();
            let id = unsafe {
                let uuid: Retained<AnyObject> = msg_send![peripheral, identifier];
                let s: Retained<NSString> = msg_send![&*uuid, UUIDString];
                s.to_string()
            };
            let adv_name = {
                let key = NSString::from_str("kCBAdvDataLocalName");
                advertisement_data.objectForKey(&key).and_then(|obj| {
                    let s: Option<Retained<NSString>> = unsafe {
                        let is_str: Bool = msg_send![&*obj, isKindOfClass: AnyClass::get(c"NSString")?];
                        if is_str.as_bool() {
                            Some(Retained::cast_unchecked::<NSString>(obj))
                        } else {
                            None
                        }
                    };
                    s.map(|ns| ns.to_string())
                })
            };
            let periph_name: Option<String> = unsafe {
                let name: Option<Retained<NSString>> = msg_send![peripheral, name];
                name.map(|n| n.to_string())
            };
            let raw_name = adv_name
                .filter(|s| !s.is_empty())
                .or(periph_name.filter(|s| !s.is_empty()))
                .unwrap_or_default();
            let is_named = !raw_name.is_empty();
            let display_name = if is_named { raw_name.clone() } else { id.clone() };

            unsafe {
                let ptr: *mut AnyObject = msg_send![peripheral, retain];
                if let Some(retained) = Retained::from_raw(ptr) {
                    self.ivars()
                        .peripherals
                        .borrow_mut()
                        .insert(id.clone(), retained);
                }
            }

            let (changed, is_first, is_new_named) = {
                let mut map = self.ivars().devices.borrow_mut();
                let was_empty = map.is_empty();
                let prev = map.get(&id);
                let is_new = prev.is_none();
                let did_change = prev
                    .map(|p| p.rssi != value || p.name != display_name)
                    .unwrap_or(true);
                map.insert(
                    id.clone(),
                    DiscoveredDevice {
                        id: id.clone(),
                        name: display_name,
                        rssi: value,
                        last_seen: Instant::now(),
                        is_named,
                    },
                );
                (did_change, was_empty, is_new && is_named)
            };

            if changed {
                let now = Instant::now();
                let due = self
                    .ivars()
                    .last_devices_push
                    .borrow()
                    .map(|t| now.duration_since(t) >= Duration::from_secs(1))
                    .unwrap_or(true);
                if is_first || is_new_named || due {
                    *self.ivars().last_devices_push.borrow_mut() = Some(now);
                    *self.ivars().devices_dirty.borrow_mut() = false;
                    let sorted = self.sorted_devices();
                    if let Some(cb) = self.ivars().sink.borrow().on_devices_update.as_ref() {
                        cb(sorted);
                    }
                } else {
                    // Coalesce high-frequency RSSI jitter; flushed by Coordinator::tick().
                    *self.ivars().devices_dirty.borrow_mut() = true;
                }
            }
            if let Some(cb) = self.ivars().sink.borrow().on_rssi.as_ref() {
                cb(id, value);
            }
        }

        #[unsafe(method(centralManager:didConnectPeripheral:))]
        fn central_manager_did_connect(&self, _central: &AnyObject, peripheral: &AnyObject) {
            unsafe {
                let _: () = msg_send![peripheral, setDelegate: self];
                let _: () = msg_send![peripheral, readRSSI];
            }
        }

        #[unsafe(method(centralManager:didFailToConnectPeripheral:error:))]
        fn central_manager_did_fail_to_connect(
            &self,
            _central: &AnyObject,
            peripheral: &AnyObject,
            _error: Option<&NSError>,
        ) {
            let id = unsafe {
                let uuid: Retained<AnyObject> = msg_send![peripheral, identifier];
                let s: Retained<NSString> = msg_send![&*uuid, UUIDString];
                s.to_string()
            };
            self.ivars().peripherals.borrow_mut().remove(&id);
        }

        #[unsafe(method(centralManager:didDisconnectPeripheral:error:))]
        fn central_manager_did_disconnect(
            &self,
            central: &AnyObject,
            _peripheral: &AnyObject,
            _error: Option<&NSError>,
        ) {
            let state: i64 = unsafe { msg_send![central, state] };
            if state == 5 {
                self.start_scan_inner(central);
            }
        }

        #[unsafe(method(peripheral:didReadRSSI:error:))]
        fn peripheral_did_read_rssi(
            &self,
            peripheral: &AnyObject,
            rssi: &NSNumber,
            _error: Option<&NSError>,
        ) {
            let id = unsafe {
                let uuid: Retained<AnyObject> = msg_send![peripheral, identifier];
                let s: Retained<NSString> = msg_send![&*uuid, UUIDString];
                s.to_string()
            };
            let value = rssi.intValue();
            if let Some(cb) = self.ivars().sink.borrow().on_rssi.as_ref() {
                cb(id, value);
            }
        }
    }
);

impl DelegateIvars {
    fn on_state_change_ref(&self) -> Option<impl Fn(i64) + '_> {
        if self.sink.borrow().on_state_change.is_some() {
            Some(move |state| {
                if let Some(cb) = self.sink.borrow().on_state_change.as_ref() {
                    cb(state);
                }
            })
        } else {
            None
        }
    }
}

impl NKCentralDelegate {
    fn new(mtm: MainThreadMarker, sink: Rc<RefCell<BLECallbackSink>>) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(DelegateIvars {
            sink,
            devices: RefCell::new(HashMap::new()),
            peripherals: RefCell::new(HashMap::new()),
            is_scanning: RefCell::new(false),
            devices_dirty: RefCell::new(false),
            last_devices_push: RefCell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn start_scan_inner(&self, central: &AnyObject) {
        let state: i64 = unsafe { msg_send![central, state] };
        if state != 5 || *self.ivars().is_scanning.borrow() {
            return;
        }
        unsafe {
            let key = NSString::from_str("kCBScanOptionAllowDuplicates");
            let val = NSNumber::new_bool(true);
            let options = NSDictionary::from_slices(&[&*key], &[&*val]);
            let _: () = msg_send![
                central,
                scanForPeripheralsWithServices: std::ptr::null::<AnyObject>(),
                options: &*options
            ];
        }
        *self.ivars().is_scanning.borrow_mut() = true;
    }

    fn sorted_devices(&self) -> Vec<DiscoveredDevice> {
        let mut list: Vec<DiscoveredDevice> = self.ivars().devices.borrow().values().cloned().collect();
        // Bucket RSSI in 5 dBm steps so minor jitter does not constantly reorder rows.
        list.sort_by(|a, b| {
            b.rssi
                .div_euclid(5)
                .cmp(&a.rssi.div_euclid(5))
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    fn take_devices_if_dirty(&self) -> Option<Vec<DiscoveredDevice>> {
        if !*self.ivars().devices_dirty.borrow() {
            return None;
        }
        *self.ivars().devices_dirty.borrow_mut() = false;
        *self.ivars().last_devices_push.borrow_mut() = Some(Instant::now());
        Some(self.sorted_devices())
    }

    /// Removes devices not seen in the last 20s and releases stale peripheral references.
    /// Returns the updated sorted device list if anything was removed, avoiding
    /// synchronous delegate callbacks that could re-enter the coordinator.
    fn sweep_stale(&self) -> Option<Vec<DiscoveredDevice>> {
        let cutoff = Instant::now() - Duration::from_secs(20);
        let removed_ids: Vec<String> = {
            let mut map = self.ivars().devices.borrow_mut();
            let stale: Vec<String> = map
                .iter()
                .filter(|(_, dev)| dev.last_seen < cutoff)
                .map(|(id, _)| id.clone())
                .collect();
            for id in &stale {
                map.remove(id);
            }
            stale
        };
        if removed_ids.is_empty() {
            return None;
        }
        let mut peripherals = self.ivars().peripherals.borrow_mut();
        for id in &removed_ids {
            peripherals.remove(id);
        }
        drop(peripherals);
        Some(self.sorted_devices())
    }
}

pub struct BLEMonitor {
    central: Retained<AnyObject>,
    delegate: Retained<NKCentralDelegate>,
}

impl BLEMonitor {
    pub fn new(mtm: MainThreadMarker, sink: Rc<RefCell<BLECallbackSink>>) -> Self {
        let delegate = NKCentralDelegate::new(mtm, sink);
        let cls = AnyClass::get(c"CBCentralManager").expect("CoreBluetooth CBCentralManager");
        let central: Retained<AnyObject> = unsafe {
            let obj = msg_send![cls, alloc];
            let opt_key = NSString::from_str("kCBManagerOptionShowPowerAlert");
            let opt_val = NSNumber::new_bool(true);
            let options = NSDictionary::from_slices(&[&*opt_key], &[&*opt_val]);
            msg_send![
                obj,
                initWithDelegate: &*delegate,
                queue: std::ptr::null::<AnyObject>(),
                options: &*options
            ]
        };
        Self { central, delegate }
    }

    pub fn start_scanning(&self) {
        self.delegate.start_scan_inner(&self.central);
    }

    pub fn stop_scanning(&self) {
        if *self.delegate.ivars().is_scanning.borrow() {
            unsafe {
                let _: () = msg_send![&*self.central, stopScan];
            }
            *self.delegate.ivars().is_scanning.borrow_mut() = false;
        }
    }

    pub fn sweep_stale(&self) -> Option<Vec<DiscoveredDevice>> {
        self.delegate.sweep_stale()
    }

    pub fn take_devices_if_dirty(&self) -> Option<Vec<DiscoveredDevice>> {
        self.delegate.take_devices_if_dirty()
    }
}
