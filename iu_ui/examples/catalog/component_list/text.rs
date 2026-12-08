use crate::app::theme::Theme;
use iu_ui::*;
use michiu::prelude::*;

pub(crate) fn container() -> Entity {
    wrapper([
        section(
            "Header",
            [
                SimpleText::new("Header1 123 見出し").header1().build(),
                SimpleText::new("Header2 123 見出し").header2().build(),
                SimpleText::new("Header3 123 見出し").header3().build(),
                SimpleText::new("Header4 123 見出し").header4().build(),
                SimpleText::new("Header5 123 見出し").header5().build(),
            ],
        ),
        section(
            "Body and Caption",
            [
                SimpleText::new("Large 123 ラベル")
                    .body_large()
                    .build(),
                SimpleText::new("Body 123 ラベル").body().build(),
                SimpleText::new("Caption 123 ラベル").caption().build(),
            ],
        ),
        section(
            "Bold",
            [
                SimpleText::new("Bold (700)").bold().header3().build(),
                SimpleText::new("Semibold (600)")
                    .semibold()
                    .header3()
                    .build(),
                SimpleText::new("Normal (400)")
                    .normal()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "OnSolid",
            [
                SimpleText::new("Variant: OnSolid").solid().header1().build(),
                SimpleText::new("Variant: OnSolid").solid().header2().build(),
                SimpleText::new("Variant: OnSolid").solid().header3().build(),
                SimpleText::new("Variant: OnSolid").solid().header4().build(),
                SimpleText::new("Variant: OnSolid").solid().header5().build(),
                SimpleText::new("Variant: OnSolid").solid()
                    .body_large()
                    .build(),
                SimpleText::new("Variant: OnSolid").solid().body().build(),
                SimpleText::new("Variant: OnSolid").solid().caption().build(),
            ],
        ),
        section(
            "OnBackground",
            [
                SimpleText::new("Variant: OnBackground").background().header1().build(),
                SimpleText::new("Variant: OnBackground").background().header2().build(),
                SimpleText::new("Variant: OnBackground").background().header3().build(),
                SimpleText::new("Variant: OnBackground").background().header4().build(),
                SimpleText::new("Variant: OnBackground").background().header5().build(),
                SimpleText::new("Variant: OnBackground").background()
                    .body_large()
                    .build(),
                SimpleText::new("Variant: OnBackground").background().body().build(),
                SimpleText::new("Variant: OnBackground").background().caption().build(),
            ],
        ),
        section(
            "Accent",
            [
                SimpleText::new("Variant: Accent").accent().header1().build(),
                SimpleText::new("Variant: Accent").accent().header2().build(),
                SimpleText::new("Variant: Accent").accent().header3().build(),
                SimpleText::new("Variant: Accent").accent().header4().build(),
                SimpleText::new("Variant: Accent").accent().header5().build(),
                SimpleText::new("Variant: Accent").accent()
                    .body_large()
                    .build(),
                SimpleText::new("Variant: Accent").accent().body().build(),
                SimpleText::new("Variant: Accent").accent().caption().build(),
            ],
        ),
        section(
            "Gray",
            [
                SimpleText::new("Variant: Gray").gray().header1().build(),
                SimpleText::new("Variant: Gray").gray().header2().build(),
                SimpleText::new("Variant: Gray").gray().header3().build(),
                SimpleText::new("Variant: Gray").gray().header4().build(),
                SimpleText::new("Variant: Gray").gray().header5().build(),
                SimpleText::new("Variant: Gray").gray()
                    .body_large()
                    .build(),
                SimpleText::new("Variant: Gray").gray().body().build(),
                SimpleText::new("Variant: Gray").gray().caption().build(),
            ],
        ),
        section(
            "Destructive",
            [
                SimpleText::new("Intent: Destructive").destructive().header1().build(),
                SimpleText::new("Intent: Destructive").destructive().header2().build(),
                SimpleText::new("Intent: Destructive").destructive().header3().build(),
                SimpleText::new("Intent: Destructive").destructive().header4().build(),
                SimpleText::new("Intent: Destructive").destructive().header5().build(),
                SimpleText::new("Intent: Destructive").destructive()
                    .body_large()
                    .build(),
                SimpleText::new("Intent: Destructive").destructive().body().build(),
                SimpleText::new("Intent: Destructive").destructive().caption().build(),
            ],
        ),
        section(
            "Success",
            [
                SimpleText::new("Intent: Success").success().header1().build(),
                SimpleText::new("Intent: Success").success().header2().build(),
                SimpleText::new("Intent: Success").success().header3().build(),
                SimpleText::new("Intent: Success").success().header4().build(),
                SimpleText::new("Intent: Success").success().header5().build(),
                SimpleText::new("Intent: Success").success()
                    .body_large()
                    .build(),
                SimpleText::new("Intent: Success").success().body().build(),
                SimpleText::new("Intent: Success").success().caption().build(),
            ],
        ),
        section(
            "Warning",
            [
                SimpleText::new("Intent: Warning").warning().header1().build(),
                SimpleText::new("Intent: Warning").warning().header2().build(),
                SimpleText::new("Intent: Warning").warning().header3().build(),
                SimpleText::new("Intent: Warning").warning().header4().build(),
                SimpleText::new("Intent: Warning").warning().header5().build(),
                SimpleText::new("Intent: Warning").warning()
                    .body_large()
                    .build(),
                SimpleText::new("Intent: Warning").warning().body().build(),
                SimpleText::new("Intent: Warning").warning().caption().build(),
            ],
        ),
        section(
            "Disable",
            [
                SimpleText::new("Actived").actived().header3().build(),
                SimpleText::new("Disabled")
                    .disabled()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "RTL (Right to Left)",
            [
                SimpleText::new("☆ من اليمين إلى اليسار")
                    .rtl()
                    .header3()
                    .build(),
                SimpleText::new("☆ מימין לשמאל")
                    .rtl()
                    .header3()
                    .build(),
                SimpleText::new("☆ از راست به چپ")
                    .rtl()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Selectable",
            [
                SimpleText::new("Selectable")
                    .selectable()
                    .header3()
                    .build(),
                SimpleText::new("Unselectable")
                    .unselectable()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Auto Wrap",
            [
                SimpleText::new("ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZ")
                    .wrap_deny()
                    .header3()
                    .build(),
                SimpleText::new("absdefghijklmnopqrstuvwxyzabsdefghijklmnopqrstuvwxyzabsdefghijklmnopqrstuvwxyz")
                    .wrap_allow()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Align",
            [
                SimpleText::new("Start")
                    .align_start()
                    .header3()
                    .build(),
                SimpleText::new("Center")
                    .align_center()
                    .header3()
                    .build(),
                SimpleText::new("End")
                    .align_end()
                    .header3()
                    .build(),
                SimpleText::new("☆ البداية")
                    .align_start()
                    .rtl()
                    .header3()
                    .build(),
                SimpleText::new("☆ االوسط")
                    .align_center()
                    .rtl()
                    .header3()
                    .build(),
                SimpleText::new("☆ االنهاية")
                    .align_end()
                    .rtl()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Monospace",
            [
                SimpleText::new("SanSerif 1234567890").sans_serif().header3().build(),
                SimpleText::new("Monospace 1234567890")
                    .monospace()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Overflow",
            [
                SimpleText::new("VisibleVisibleVisibleVisibleVisibleVisibleVisibleVisible")
                    .overflow_visible()
                    .header3()
                    .build(),
                SimpleText::new("CenterCenterCenterCenterCenterCenterCenterCenterCenter")
                    .overflow_hidden()
                    .header3()
                    .build(),
            ],
        ),
        section(
            "Description",
            [
                SimpleText::new("Description")
                    .desc("This is Description sample")
                    .header3()
                    .build(),
            ],
        ),
    ])
}

fn wrapper<I>(e: I) -> Entity
where
    I: IntoIterator<Item = Entity>,
{
    v_flex(ii().gap(40.0).p(20.0).r(3.0).size_max()).children(e)
}

fn section<I>(s: &'static str, e: I) -> Entity
where
    I: IntoIterator<Item = Entity>,
{
    v_flex(ii().gap(20.0)).children([
        SimpleText::new(s).header3().background().build(),
        v_flex(
            ii().r(3.0)
                .w(500.0)
                .p(20.0)
                .border_solid(1.0)
                .border_color(dynamic(|t: &Theme| t.border)),
        )
        .children(e),
    ])
}
