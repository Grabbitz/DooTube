//! Thin wrapper around macOS Keychain (`Security.framework`) generic password items.
use std::{ffi::c_void, ptr};

const UTF8_ENCODING: u32 = 0x0800_0100;
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: *const c_void;
    static kSecClassGenericPassword: *const c_void;
    static kSecAttrService: *const c_void;
    static kSecAttrAccount: *const c_void;
    static kSecValueData: *const c_void;
    static kSecReturnData: *const c_void;
    static kSecMatchLimit: *const c_void;
    static kSecMatchLimitOne: *const c_void;
    fn SecItemCopyMatching(query: *const c_void, result: *mut *const c_void) -> i32;
    fn SecItemAdd(attributes: *const c_void, result: *mut *const c_void) -> i32;
    fn SecItemUpdate(query: *const c_void, attributes_to_update: *const c_void) -> i32;
    fn SecItemDelete(query: *const c_void) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    fn CFRelease(value: *const c_void);
    fn CFStringCreateWithBytes(
        alloc: *const c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external_representation: u8,
    ) -> *const c_void;
    fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize) -> *const c_void;
    fn CFDataGetLength(the_data: *const c_void) -> isize;
    fn CFDataGetBytePtr(the_data: *const c_void) -> *const u8;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
}

struct CfRef(*const c_void);

impl Drop for CfRef {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_str(text: &str) -> CfRef {
    let ptr = unsafe {
        CFStringCreateWithBytes(
            ptr::null(),
            text.as_ptr(),
            text.len() as isize,
            UTF8_ENCODING,
            0,
        )
    };
    CfRef(ptr)
}

fn cf_data(bytes: &[u8]) -> CfRef {
    CfRef(unsafe { CFDataCreate(ptr::null(), bytes.as_ptr(), bytes.len() as isize) })
}

fn cf_dict(pairs: &[(*const c_void, *const c_void)]) -> CfRef {
    let keys: Vec<*const c_void> = pairs.iter().map(|(k, _)| *k).collect();
    let values: Vec<*const c_void> = pairs.iter().map(|(_, v)| *v).collect();
    let ptr = unsafe {
        CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            pairs.len() as isize,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        )
    };
    CfRef(ptr)
}

pub(crate) fn has_item(service: &str, account: &str) -> bool {
    let service = cf_str(service);
    let account = cf_str(account);
    if service.0.is_null() || account.0.is_null() {
        return false;
    }
    let query = unsafe {
        cf_dict(&[
            (kSecClass, kSecClassGenericPassword),
            (kSecAttrService, service.0),
            (kSecAttrAccount, account.0),
            (kSecMatchLimit, kSecMatchLimitOne),
        ])
    };
    if query.0.is_null() {
        return false;
    }
    unsafe { SecItemCopyMatching(query.0, ptr::null_mut()) == 0 }
}

pub(crate) fn get(service: &str, account: &str) -> String {
    let service = cf_str(service);
    let account = cf_str(account);
    if service.0.is_null() || account.0.is_null() {
        return String::new();
    }
    let query = unsafe {
        cf_dict(&[
            (kSecClass, kSecClassGenericPassword),
            (kSecAttrService, service.0),
            (kSecAttrAccount, account.0),
            (kSecReturnData, kCFBooleanTrue),
            (kSecMatchLimit, kSecMatchLimitOne),
        ])
    };
    if query.0.is_null() {
        return String::new();
    }
    let mut out = ptr::null();
    let status = unsafe { SecItemCopyMatching(query.0, &mut out) };
    let data = CfRef(out);
    if status != 0 || data.0.is_null() {
        return String::new();
    }
    let len = unsafe { CFDataGetLength(data.0) };
    if len <= 0 {
        return String::new();
    }
    let ptr = unsafe { CFDataGetBytePtr(data.0) };
    if ptr.is_null() {
        return String::new();
    }
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len as usize) }).into_owned()
}

pub(crate) fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
    let service = cf_str(service);
    let account = cf_str(account);
    if service.0.is_null() || account.0.is_null() {
        return Err("Keychain string allocation failed".into());
    }
    let query = unsafe {
        cf_dict(&[
            (kSecClass, kSecClassGenericPassword),
            (kSecAttrService, service.0),
            (kSecAttrAccount, account.0),
        ])
    };
    if query.0.is_null() {
        return Err("Keychain query allocation failed".into());
    }
    let status = if value.is_empty() {
        let s = unsafe { SecItemDelete(query.0) };
        if s == ERR_SEC_ITEM_NOT_FOUND { 0 } else { s }
    } else {
        let data = cf_data(value.as_bytes());
        if data.0.is_null() {
            return Err("Keychain data allocation failed".into());
        }
        let update = unsafe { cf_dict(&[(kSecValueData, data.0)]) };
        if update.0.is_null() {
            return Err("Keychain update allocation failed".into());
        }
        let s = unsafe { SecItemUpdate(query.0, update.0) };
        if s == ERR_SEC_ITEM_NOT_FOUND {
            let attrs = unsafe {
                cf_dict(&[
                    (kSecClass, kSecClassGenericPassword),
                    (kSecAttrService, service.0),
                    (kSecAttrAccount, account.0),
                    (kSecValueData, data.0),
                ])
            };
            if attrs.0.is_null() {
                return Err("Keychain attributes allocation failed".into());
            }
            unsafe { SecItemAdd(attrs.0, ptr::null_mut()) }
        } else {
            s
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("Keychain error {status}"))
    }
}
