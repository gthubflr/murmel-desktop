//! Kleine Hilfe für die Windows-Bedienungshilfen (UI Automation), mit der Murmel Thunderbird
//! bedient: Elemente über ihre Kennung finden, Werte setzen, Knöpfe drücken.
//!
//! Die Kennungen (`sidePanelNewEvent`, `item-title`, `event-starttime` …) sind die von
//! Thunderbird selbst vergebenen Ids und wurden an Thunderbird 162 (deutsch) geprüft.

use chrono::{Datelike, Local, Timelike};
use windows::core::{Interface, BSTR};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationValuePattern, IUIAutomationWindowPattern,
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_NamePropertyId, UIA_PROPERTY_ID, UIA_SelectionItemPatternId, UIA_ValuePatternId,
    UIA_WindowPatternId,
};

/// `ControlType.Edit`.
const EDIT: i32 = 50004;

pub struct Ui {
    uia: IUIAutomation,
}

pub struct El {
    element: IUIAutomationElement,
    pub id: String,
    pub name: String,
    pub control_type: i32,
}

impl Ui {
    pub fn new() -> Option<Ui> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            Some(Ui { uia })
        }
    }

    fn describe(element: IUIAutomationElement) -> El {
        unsafe {
            El {
                id: element.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                name: element.CurrentName().map(|s| s.to_string()).unwrap_or_default(),
                control_type: element.CurrentControlType().map(|t| t.0).unwrap_or(0),
                element,
            }
        }
    }

    fn descendants(&self, root: &IUIAutomationElement) -> Vec<El> {
        unsafe {
            let Ok(all) = self.uia.CreateTrueCondition().and_then(|c| root.FindAll(TreeScope_Descendants, &c)) else {
                return Vec::new();
            };
            let count = all.Length().unwrap_or(0);
            (0..count).filter_map(|i| all.GetElement(i).ok()).map(Ui::describe).collect()
        }
    }

    /// Alle Elemente unterhalb des Fensters.
    pub fn all(&self, hwnd: isize) -> Vec<El> {
        unsafe {
            match self.uia.ElementFromHandle(HWND(hwnd as *mut _)) {
                Ok(root) => self.descendants(&root),
                Err(_) => Vec::new(),
            }
        }
    }

    /// Elemente, deren Eigenschaft `property` den Wert `value` hat. Die Suche läuft in Thunderbird
    /// selbst (eine Anfrage). Alle Elemente von hier aus durchzugehen braucht je Element mehrere
    /// Aufrufe zwischen den Prozessen und dauert bei großen Fenstern Sekunden bis Minuten.
    fn search(&self, root: &IUIAutomationElement, property: UIA_PROPERTY_ID, value: VARIANT, first_only: bool) -> Vec<El> {
        unsafe {
            let Ok(condition) = self.uia.CreatePropertyCondition(property, &value) else { return Vec::new() };
            if first_only {
                return root
                    .FindFirst(TreeScope_Descendants, &condition)
                    .map(|e| vec![Ui::describe(e)])
                    .unwrap_or_default();
            }
            let Ok(all) = root.FindAll(TreeScope_Descendants, &condition) else { return Vec::new() };
            let count = all.Length().unwrap_or(0);
            (0..count).filter_map(|i| all.GetElement(i).ok()).map(Ui::describe).collect()
        }
    }

    fn root(&self, hwnd: isize) -> Option<IUIAutomationElement> {
        unsafe { self.uia.ElementFromHandle(HWND(hwnd as *mut _)).ok() }
    }

    /// Das erste Element mit dieser Kennung.
    pub fn find(&self, hwnd: isize, id: &str) -> Option<El> {
        let root = self.root(hwnd)?;
        self.search(&root, UIA_AutomationIdPropertyId, VARIANT::from(BSTR::from(id)), true).into_iter().next()
    }

    /// Alle Elemente mit genau diesem Namen (z. B. Knopf „Nicht speichern“).
    pub fn find_by_name(&self, hwnd: isize, name: &str) -> Vec<El> {
        match self.root(hwnd) {
            Some(root) => self.search(&root, UIA_NamePropertyId, VARIANT::from(BSTR::from(name)), false),
            None => Vec::new(),
        }
    }

    /// Der alte, langsame Weg (alle Elemente durchlaufen), nur zum Vergleich in Tests.
    pub fn find_slow(&self, hwnd: isize, id: &str) -> Option<El> {
        self.all(hwnd).into_iter().find(|e| e.id == id)
    }

    /// Die Eingabefelder (mit Wert) innerhalb eines Elements, in Bildschirmreihenfolge.
    pub fn edits_in(&self, group: &El) -> Vec<El> {
        self.search(&group.element, UIA_ControlTypePropertyId, VARIANT::from(EDIT), false)
            .into_iter()
            .filter(|e| e.value().is_some())
            .collect()
    }
}

impl El {
    pub fn value(&self) -> Option<String> {
        unsafe {
            let pattern = self.element.GetCurrentPattern(UIA_ValuePatternId).ok()?;
            let pattern: IUIAutomationValuePattern = pattern.cast().ok()?;
            pattern.CurrentValue().ok().map(|v| v.to_string())
        }
    }

    pub fn set_value(&self, text: &str) -> bool {
        unsafe {
            let Ok(pattern) = self.element.GetCurrentPattern(UIA_ValuePatternId) else { return false };
            let Ok(pattern) = pattern.cast::<IUIAutomationValuePattern>() else { return false };
            pattern.SetValue(&BSTR::from(text)).is_ok()
        }
    }

    pub fn invoke(&self) -> bool {
        unsafe {
            let Ok(pattern) = self.element.GetCurrentPattern(UIA_InvokePatternId) else { return false };
            let Ok(pattern) = pattern.cast::<IUIAutomationInvokePattern>() else { return false };
            pattern.Invoke().is_ok()
        }
    }

    /// Wählt einen Listeneintrag.
    pub fn select(&self) -> bool {
        unsafe {
            let Ok(pattern) = self.element.GetCurrentPattern(UIA_SelectionItemPatternId) else { return false };
            let Ok(pattern) = pattern.cast::<IUIAutomationSelectionItemPattern>() else { return false };
            pattern.Select().is_ok()
        }
    }

    /// Drücken oder, bei Listeneinträgen, auswählen.
    pub fn activate(&self) -> bool {
        self.invoke() || self.select()
    }
}

/// Schließt ein Fenster wie der Schließen-Knopf.
pub fn close_window(ui: &Ui, hwnd: isize) -> bool {
    unsafe {
        let Ok(root) = ui.uia.ElementFromHandle(HWND(hwnd as *mut _)) else { return false };
        let Ok(pattern) = root.GetCurrentPattern(UIA_WindowPatternId) else { return false };
        let Ok(pattern) = pattern.cast::<IUIAutomationWindowPattern>() else { return false };
        pattern.Close().is_ok()
    }
}

/// Datum so schreiben, wie das Feld es schon zeigt (aus dem vorhandenen Wert abgeleitet).
pub fn date_like(existing: &str, date: chrono::NaiveDate) -> Option<String> {
    let pad = |n: u32, width: usize, like: &str| if like.len() >= width { format!("{n:0width$}") } else { n.to_string() };
    let parts: Vec<&str> = existing.split(['.', '/', '-']).collect();
    if parts.len() != 3 {
        return None;
    }
    let sep = existing.chars().find(|c| matches!(c, '.' | '/' | '-'))?;
    let (d, m, y) = (date.day(), date.month(), date.year() as u32);
    let today = Local::now().date_naive();
    let text = match sep {
        '.' => format!("{}.{}.{}", pad(d, 2, parts[0]), pad(m, 2, parts[1]), y),
        '-' if parts[0].len() == 4 => format!("{y}-{}-{}", pad(m, 2, parts[1]), pad(d, 2, parts[2])),
        '/' if parts[0].parse::<u32>().ok() == Some(today.day()) && today.day() > 12 => {
            format!("{}/{}/{}", pad(d, 2, parts[0]), pad(m, 2, parts[1]), y)
        }
        '/' => format!("{}/{}/{}", pad(m, 2, parts[0]), pad(d, 2, parts[1]), y),
        _ => return None,
    };
    Some(text)
}

/// Zeit im 24-Stunden-Format; Felder mit AM/PM bleiben unberührt.
pub fn time_like(existing: &str, hour: u32, minute: u32) -> Option<String> {
    if existing.to_lowercase().contains('m') {
        return None;
    }
    Some(format!("{hour:02}:{minute:02}"))
}

/// Setzt Datum und Uhrzeit in der Gruppe `group_id` (`event-starttime` oder `event-endtime`).
pub fn fill_group(ui: &Ui, dialog: isize, group_id: &str, when: chrono::NaiveDateTime) -> usize {
    let Some(group) = ui.find(dialog, group_id) else { return 0 };
    let mut set = 0;
    for edit in ui.edits_in(&group) {
        let Some(old) = edit.value() else { continue };
        let new = if old.contains(':') {
            time_like(&old, when.hour(), when.minute())
        } else {
            date_like(&old, when.date())
        };
        if let Some(new) = new {
            if edit.set_value(&new) {
                set += 1;
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }
    set
}

