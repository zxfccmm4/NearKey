//! Stores the macOS login password in the login Keychain, readable while the
//! screen is locked (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`).
//! Never logs the value.

use core_foundation::base::{CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::CFMutableDictionary;
use core_foundation::string::CFString;
use security_framework_sys::base::errSecSuccess;
use security_framework_sys::item::{
    kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword, kSecMatchLimit,
    kSecReturnData, kSecValueData,
};
use security_framework_sys::keychain_item::{SecItemAdd, SecItemCopyMatching, SecItemDelete};
use std::ptr;

extern "C" {
    static kSecAttrAccessible: core_foundation_sys::string::CFStringRef;
    static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: core_foundation_sys::string::CFStringRef;
    static kSecMatchLimitOne: core_foundation_sys::string::CFStringRef;
}

const SERVICE: &str = "com.steve.nearkey.unlock";

fn current_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "unknown".to_string())
}

pub struct KeychainStore;

impl KeychainStore {
    pub fn has_password() -> bool {
        unsafe {
            let mut query: CFMutableDictionary<CFString, CFTypeRef> = CFMutableDictionary::new();
            let class_k = CFString::wrap_under_get_rule(kSecClass);
            let svc_k = CFString::wrap_under_get_rule(kSecAttrService);
            let acc_k = CFString::wrap_under_get_rule(kSecAttrAccount);
            let svc_v = CFString::from_static_string(SERVICE);
            let acc_v = CFString::new(&current_username());
            let ret_data = CFBoolean::false_value();
            query.set(class_k, kSecClassGenericPassword as CFTypeRef);
            query.set(svc_k, svc_v.as_CFTypeRef());
            query.set(acc_k, acc_v.as_CFTypeRef());
            query.set(
                CFString::wrap_under_get_rule(kSecReturnData),
                ret_data.as_CFTypeRef(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecMatchLimit),
                kSecMatchLimitOne as CFTypeRef,
            );
            let status = SecItemCopyMatching(query.as_concrete_TypeRef(), ptr::null_mut());
            status == errSecSuccess
        }
    }

    pub fn save(password: &str) -> bool {
        if password.is_empty() {
            return false;
        }
        Self::delete_password();
        unsafe {
            let mut add: CFMutableDictionary<CFString, CFTypeRef> = CFMutableDictionary::new();
            let svc_v = CFString::from_static_string(SERVICE);
            let acc_v = CFString::new(&current_username());
            let val_v = CFData::from_buffer(password.as_bytes());
            add.set(
                CFString::wrap_under_get_rule(kSecClass),
                kSecClassGenericPassword as CFTypeRef,
            );
            add.set(
                CFString::wrap_under_get_rule(kSecAttrService),
                svc_v.as_CFTypeRef(),
            );
            add.set(
                CFString::wrap_under_get_rule(kSecAttrAccount),
                acc_v.as_CFTypeRef(),
            );
            add.set(
                CFString::wrap_under_get_rule(kSecValueData),
                val_v.as_CFTypeRef(),
            );
            add.set(
                CFString::wrap_under_get_rule(kSecAttrAccessible),
                kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly as CFTypeRef,
            );
            SecItemAdd(add.as_concrete_TypeRef(), ptr::null_mut()) == errSecSuccess
        }
    }

    pub fn read_password() -> Option<String> {
        unsafe {
            let mut query: CFMutableDictionary<CFString, CFTypeRef> = CFMutableDictionary::new();
            let svc_v = CFString::from_static_string(SERVICE);
            let acc_v = CFString::new(&current_username());
            let ret_data = CFBoolean::true_value();
            query.set(
                CFString::wrap_under_get_rule(kSecClass),
                kSecClassGenericPassword as CFTypeRef,
            );
            query.set(
                CFString::wrap_under_get_rule(kSecAttrService),
                svc_v.as_CFTypeRef(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecAttrAccount),
                acc_v.as_CFTypeRef(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecReturnData),
                ret_data.as_CFTypeRef(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecMatchLimit),
                kSecMatchLimitOne as CFTypeRef,
            );

            let mut item: CFTypeRef = ptr::null();
            let status = SecItemCopyMatching(query.as_concrete_TypeRef(), &mut item);
            if status != errSecSuccess || item.is_null() {
                return None;
            }
            let data = CFData::wrap_under_create_rule(item as _);
            String::from_utf8(data.bytes().to_vec()).ok()
        }
    }

    pub fn delete_password() {
        unsafe {
            let mut query: CFMutableDictionary<CFString, CFTypeRef> = CFMutableDictionary::new();
            let svc_v = CFString::from_static_string(SERVICE);
            let acc_v = CFString::new(&current_username());
            query.set(
                CFString::wrap_under_get_rule(kSecClass),
                kSecClassGenericPassword as CFTypeRef,
            );
            query.set(
                CFString::wrap_under_get_rule(kSecAttrService),
                svc_v.as_CFTypeRef(),
            );
            query.set(
                CFString::wrap_under_get_rule(kSecAttrAccount),
                acc_v.as_CFTypeRef(),
            );
            let _ = SecItemDelete(query.as_concrete_TypeRef());
        }
    }
}
