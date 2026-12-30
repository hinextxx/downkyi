use crate::{Error, Result};

// Only a random account identifier is persisted in Turso.
const SERVICE: &str = "app.downkyi.native.bilibili";

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn entry(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, account).map_err(|_| Error::Invalid("系统凭据服务不可用".into()))
}

pub async fn read(account: String) -> Result<String> {
    if account.is_empty() {
        return Ok(String::new());
    }
    #[cfg(target_os = "macos")]
    return tokio::task::spawn_blocking(move || {
        match security_framework::passwords::get_generic_password(SERVICE, &account) {
            Ok(bytes) => String::from_utf8(bytes)
                .map_err(|_| Error::Invalid("钥匙串中的登录信息无效".into())),
            Err(e) if e.code() == -25300 => Ok(String::new()),
            Err(_) => Err(Error::Invalid("无法读取登录信息，请解锁系统钥匙串".into())),
        }
    })
    .await
    .map_err(|_| Error::Invalid("读取系统钥匙串失败".into()))?;
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return tokio::task::spawn_blocking(move || match entry(&account)?.get_secret() {
        Ok(bytes) => {
            String::from_utf8(bytes).map_err(|_| Error::Invalid("无法读取系统登录凭据".into()))
        }
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(_) => Err(Error::Invalid("无法读取系统登录凭据".into())),
    })
    .await
    .map_err(|_| Error::Invalid("系统凭据服务不可用".into()))?;
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    Ok(String::new())
}

pub async fn write(account: String, cookie: Option<String>) -> Result<()> {
    #[cfg(target_os = "macos")]
    return tokio::task::spawn_blocking(move || {
        use security_framework::passwords::{delete_generic_password, set_generic_password};
        let result = match cookie {
            Some(value) => {
                set_generic_password(SERVICE, &account, value.as_bytes())
                    .map_err(|_| Error::Invalid("无法保存登录信息，请检查系统钥匙串权限".into()))?;
                if security_framework::passwords::get_generic_password(SERVICE, &account)
                    .ok()
                    .as_deref()
                    != Some(value.as_bytes())
                {
                    return Err(Error::Invalid("系统钥匙串写入校验失败".into()));
                }
                Ok(())
            }
            None => match delete_generic_password(SERVICE, &account) {
                Err(e) if e.code() == -25300 => Ok(()),
                other => other,
            },
        };
        result.map_err(|_| Error::Invalid("无法更新登录信息，请检查系统钥匙串权限".into()))
    })
    .await
    .map_err(|_| Error::Invalid("更新系统钥匙串失败".into()))?;
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return tokio::task::spawn_blocking(move || {
        let entry = entry(&account)?;
        match cookie {
            Some(value) => {
                entry
                    .set_secret(value.as_bytes())
                    .map_err(|_| Error::Invalid("无法保存系统登录凭据".into()))?;
                if entry.get_secret().ok().as_deref() != Some(value.as_bytes()) {
                    let _ = entry.delete_credential();
                    return Err(Error::Invalid("无法保存系统登录凭据".into()));
                }
                Ok(())
            }
            None => match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(_) => Err(Error::Invalid("无法删除系统登录凭据".into())),
            },
        }
    })
    .await
    .map_err(|_| Error::Invalid("系统凭据服务不可用".into()))?;
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = account;
        if cookie.is_some() {
            Err(Error::Invalid("系统凭据服务不可用".into()))
        } else {
            Ok(())
        }
    }
}
