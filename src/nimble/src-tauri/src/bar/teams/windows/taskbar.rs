use ::windows::{
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Variant::VARIANT,
        },
        UI::{
            Accessibility::{
                CUIAutomation8, IUIAutomation2, IUIAutomationCondition,
                PropertyConditionFlags_MatchSubstring, TreeScope_Descendants,
                UIA_AutomationIdPropertyId,
            },
            WindowsAndMessaging::FindWindowExW,
        },
    },
    core::{PCWSTR, Result, w},
};

use super::FAMILY;

const TASKBARS: [PCWSTR; 2] = [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")];
const TIMEOUT_MS: u32 = 1_000;

pub(super) struct Taskbar {
    automation: IUIAutomation2,
    teams: IUIAutomationCondition,
}

impl Taskbar {
    pub fn open() -> Result<Self> {
        unsafe {
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            automation.SetConnectionTimeout(TIMEOUT_MS)?;
            automation.SetTransactionTimeout(TIMEOUT_MS)?;
            let teams = automation.CreatePropertyConditionEx(
                UIA_AutomationIdPropertyId,
                &VARIANT::from(FAMILY),
                PropertyConditionFlags_MatchSubstring,
            )?;
            Ok(Self { automation, teams })
        }
    }

    pub fn statuses(&self) -> Vec<String> {
        taskbars()
            .into_iter()
            .filter_map(|taskbar| self.statuses_on(taskbar).ok())
            .flatten()
            .collect()
    }

    fn statuses_on(&self, taskbar: HWND) -> Result<Vec<String>> {
        let mut statuses = Vec::new();
        unsafe {
            let buttons = self
                .automation
                .ElementFromHandle(taskbar)?
                .FindAll(TreeScope_Descendants, &self.teams)?;
            for index in 0..buttons.Length()? {
                let button = buttons.GetElement(index)?;
                statuses.extend(
                    [button.CurrentItemStatus(), button.CurrentHelpText()]
                        .into_iter()
                        .flatten()
                        .map(|text| text.to_string()),
                );
            }
        }
        Ok(statuses)
    }
}

fn taskbars() -> Vec<HWND> {
    let mut found = Vec::new();
    for class in TASKBARS {
        let mut last = None;
        while let Ok(taskbar) = unsafe { FindWindowExW(None, last, class, PCWSTR::null()) } {
            found.push(taskbar);
            last = Some(taskbar);
        }
    }
    found
}
