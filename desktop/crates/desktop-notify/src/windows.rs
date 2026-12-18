//! A toast of the app's Start menu entry. Its text is set as the text of the template's nodes, never parsed as XML, so a
//! label from a node is text.
use crate::{APP_ID, Unshown};
use windows::{
    Data::Xml::Dom::{IXmlNode, XmlDocument},
    UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType},
    Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    core::{HSTRING, Interface, Result},
};

pub(crate) fn claim_app_id() {
    // An identity that cannot be set leaves the toasts unshown, which `show` says; the app runs as before.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID)) };
}

pub(crate) fn show(title: &str, body: &str) -> std::result::Result<(), Unshown> {
    toast(title, body).map_err(|_| Unshown)
}

fn toast(title: &str, body: &str) -> Result<()> {
    let document: XmlDocument =
        ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let texts = document.GetElementsByTagName(&HSTRING::from("text"))?;
    for (index, text) in [title, body].into_iter().enumerate() {
        let node = texts.Item(index as u32)?;
        let content: IXmlNode = document.CreateTextNode(&HSTRING::from(text))?.cast()?;
        node.AppendChild(&content)?;
    }
    let notification = ToastNotification::CreateToastNotification(&document)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&notification)
}
