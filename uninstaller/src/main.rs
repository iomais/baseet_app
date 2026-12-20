// سهل — إزالة التثبيت. الملف ده بيتحط جوه مجلد التثبيت وقت التثبيت،
// وهو اللي بيشاور عليه «البرامج والميزات» في الكنترول بانل.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(dir) = exe.parent().map(|p| p.to_path_buf()) else {
        return;
    };

    if !sahl_core::install::is_installed_in(&exe) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("إزالة سهل")
            .set_description("الإزالة بتتم من النسخة المتثبتة بس.")
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
        return;
    }

    let sure = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("إزالة سهل")
        .set_description("هيتشال البرنامج وملفاته والاختصار من سطح المكتب ومن «البرامج والميزات».")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if sure != rfd::MessageDialogResult::Yes {
        return;
    }

    let keep = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("بياناتك")
        .set_description(
            "تحب تحتفظ ببياناتك؟\n\nقاعدة البيانات والنسخ الاحتياطية والإعدادات هتفضل في المجلد.\nلو اخترت «لأ» هيتمسحوا خالص ومش هيرجعوا تاني.",
        )
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    let keep_data = keep == rfd::MessageDialogResult::Yes;

    match sahl_core::install::remove_program(&dir, &exe, keep_data) {
        Ok(()) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("تمت الإزالة")
                .set_description(if keep_data {
                    "البرنامج اتشال، وبياناتك فضلت في مكانها."
                } else {
                    "البرنامج وبياناته اتشالوا."
                })
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
        Err(e) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("تعذّرت الإزالة")
                .set_description(e.as_str())
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }
}
