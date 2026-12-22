//! `SMAppService.mainApp` wrapper for macOS 13+ Launch at Login.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItemStatus {
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
    Unknown(isize),
}

impl LoginItemStatus {
    pub fn is_enabled(self) -> bool {
        matches!(self, LoginItemStatus::Enabled)
    }

    pub fn label(self) -> &'static str {
        match self {
            LoginItemStatus::NotRegistered => "未启用",
            LoginItemStatus::Enabled => "已启用",
            LoginItemStatus::RequiresApproval => "需在系统设置中批准",
            LoginItemStatus::NotFound => "未找到（需打包为 .app）",
            LoginItemStatus::Unknown(_) => "未知",
        }
    }
}

fn main_app_service() -> Option<Retained<AnyObject>> {
    let cls = objc2::runtime::AnyClass::get(c"SMAppService")?;
    let service: Option<Retained<AnyObject>> = unsafe { msg_send![cls, mainAppService] };
    service
}

pub fn status() -> LoginItemStatus {
    let Some(service) = main_app_service() else {
        return LoginItemStatus::NotFound;
    };
    let raw: isize = unsafe { msg_send![&*service, status] };
    match raw {
        0 => LoginItemStatus::NotRegistered,
        1 => LoginItemStatus::Enabled,
        2 => LoginItemStatus::RequiresApproval,
        3 => LoginItemStatus::NotFound,
        other => LoginItemStatus::Unknown(other),
    }
}

pub fn set_enabled(enable: bool) -> Result<LoginItemStatus, String> {
    let Some(service) = main_app_service() else {
        return Err("当前系统不支持 SMAppService".to_string());
    };
    let mut err: *mut NSError = std::ptr::null_mut();
    let ok: bool = unsafe {
        if enable {
            msg_send![&*service, registerAndReturnError: &mut err]
        } else {
            msg_send![&*service, unregisterAndReturnError: &mut err]
        }
    };
    if ok {
        Ok(status())
    } else if !err.is_null() {
        let desc = unsafe { (&*err).localizedDescription().to_string() };
        Err(desc)
    } else {
        Err("SMAppService 操作失败".to_string())
    }
}
