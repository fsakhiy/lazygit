use eframe::egui;

pub(super) struct UiPalette {
    pub(super) panel_bg: egui::Color32,
    pub(super) card_bg: egui::Color32,
    pub(super) card_border: egui::Color32,
    pub(super) strip_bg: egui::Color32,
    pub(super) strip_border: egui::Color32,
    pub(super) modal_card_bg: egui::Color32,
    pub(super) modal_card_border: egui::Color32,

    pub(super) title_text: egui::Color32,
    pub(super) heading_text: egui::Color32,
    pub(super) muted_text: egui::Color32,
    pub(super) status_text: egui::Color32,
    pub(super) link_text: egui::Color32,

    pub(super) badge_bg: egui::Color32,
    pub(super) badge_text: egui::Color32,

    pub(super) secondary_btn_bg: egui::Color32,
    pub(super) secondary_btn_text: egui::Color32,
    pub(super) secondary_btn_border: egui::Color32,

    pub(super) tab_selected_bg: egui::Color32,
    pub(super) tab_selected_border: egui::Color32,
    pub(super) tab_selected_text: egui::Color32,
    pub(super) tab_selected_count_bg: egui::Color32,
    pub(super) tab_selected_count_text: egui::Color32,

    pub(super) tab_idle_bg: egui::Color32,
    pub(super) tab_idle_border: egui::Color32,
    pub(super) tab_idle_text: egui::Color32,
    pub(super) tab_idle_count_bg: egui::Color32,
    pub(super) tab_idle_count_text: egui::Color32,

    pub(super) primary_btn_bg: egui::Color32,
    pub(super) primary_btn_text: egui::Color32,

    // Summary bar & staging sections
    pub(super) summary_path_text: egui::Color32,
    pub(super) summary_branch_text: egui::Color32,
    pub(super) summary_staged_text: egui::Color32,
    pub(super) summary_idle_text: egui::Color32,
    pub(super) summary_push_active_border: egui::Color32,
    pub(super) summary_push_idle_bg: egui::Color32,
    pub(super) summary_push_idle_text: egui::Color32,
    pub(super) summary_push_idle_border: egui::Color32,

    pub(super) section_staged_text: egui::Color32,
    pub(super) section_staged_badge_bg: egui::Color32,
    pub(super) section_staged_badge_text: egui::Color32,
    pub(super) section_staged_row_bg: egui::Color32,

    pub(super) section_unstaged_text: egui::Color32,
    pub(super) section_unstaged_badge_bg: egui::Color32,
    pub(super) section_unstaged_badge_text: egui::Color32,
    pub(super) section_unstaged_row_bg: egui::Color32,

    pub(super) section_untracked_text: egui::Color32,
    pub(super) section_untracked_badge_bg: egui::Color32,
    pub(super) section_untracked_badge_text: egui::Color32,
    pub(super) section_untracked_row_bg: egui::Color32,

    // Diff pane tabs & wrap toggle
    pub(super) diff_tab_active_bg: egui::Color32,
    pub(super) diff_tab_active_text: egui::Color32,
    pub(super) wrap_active_bg: egui::Color32,
    pub(super) wrap_active_text: egui::Color32,

    // Commit message panel
    pub(super) char_count_empty: egui::Color32,
    pub(super) char_count_ok: egui::Color32,
    pub(super) char_count_warn: egui::Color32,

    pub(super) commit_btn_bg: egui::Color32,
    pub(super) commit_btn_text: egui::Color32,
    pub(super) commit_btn_disabled_bg: egui::Color32,
    pub(super) commit_btn_disabled_text: egui::Color32,

    pub(super) push_btn_bg: egui::Color32,
    pub(super) push_btn_text: egui::Color32,

    pub(super) stage_gen_btn_bg: egui::Color32,
    pub(super) stage_gen_btn_text: egui::Color32,

    pub(super) gen_btn_bg: egui::Color32,
    pub(super) gen_btn_text: egui::Color32,
    pub(super) gen_btn_disabled_bg: egui::Color32,
    pub(super) gen_btn_disabled_text: egui::Color32,

    // Report modal clipboard button
    pub(super) copy_btn_bg: egui::Color32,
    pub(super) copy_btn_text: egui::Color32,
    pub(super) copy_btn_copied_bg: egui::Color32,
    pub(super) copy_btn_copied_text: egui::Color32,
}

impl UiPalette {
    pub(super) fn for_mode(light_mode: bool) -> Self {
        if light_mode {
            Self::light()
        } else {
            Self::dark()
        }
    }

    pub(super) fn dark() -> Self {
        Self {
            panel_bg: egui::Color32::from_rgb(17, 19, 24),
            card_bg: egui::Color32::from_rgb(22, 25, 33),
            card_border: egui::Color32::from_rgb(38, 44, 58),
            strip_bg: egui::Color32::from_rgb(20, 23, 30),
            strip_border: egui::Color32::from_rgb(34, 39, 52),
            modal_card_bg: egui::Color32::from_rgb(25, 29, 38),
            modal_card_border: egui::Color32::from_rgb(42, 48, 64),

            title_text: egui::Color32::from_rgb(240, 243, 248),
            heading_text: egui::Color32::from_rgb(230, 235, 248),
            muted_text: egui::Color32::from_rgb(145, 155, 175),
            status_text: egui::Color32::from_rgb(170, 180, 200),
            link_text: egui::Color32::from_rgb(130, 180, 230),

            badge_bg: egui::Color32::from_rgb(34, 40, 53),
            badge_text: egui::Color32::from_rgb(140, 150, 170),

            secondary_btn_bg: egui::Color32::from_rgb(32, 54, 88),
            secondary_btn_text: egui::Color32::from_rgb(210, 225, 255),
            secondary_btn_border: egui::Color32::from_rgb(48, 76, 120),

            tab_selected_bg: egui::Color32::from_rgb(38, 46, 62),
            tab_selected_border: egui::Color32::from_rgb(65, 82, 115),
            tab_selected_text: egui::Color32::from_rgb(240, 245, 255),
            tab_selected_count_bg: egui::Color32::from_rgb(52, 65, 92),
            tab_selected_count_text: egui::Color32::from_rgb(175, 190, 215),

            tab_idle_bg: egui::Color32::from_rgb(26, 30, 39),
            tab_idle_border: egui::Color32::from_rgb(36, 42, 54),
            tab_idle_text: egui::Color32::from_rgb(160, 170, 188),
            tab_idle_count_bg: egui::Color32::from_rgb(36, 42, 56),
            tab_idle_count_text: egui::Color32::from_rgb(175, 190, 215),

            primary_btn_bg: egui::Color32::from_rgb(45, 95, 160),
            primary_btn_text: egui::Color32::WHITE,

            summary_path_text: egui::Color32::from_rgb(140, 150, 170),
            summary_branch_text: egui::Color32::from_rgb(110, 185, 235),
            summary_staged_text: egui::Color32::from_rgb(120, 210, 150),
            summary_idle_text: egui::Color32::from_rgb(150, 160, 180),
            summary_push_active_border: egui::Color32::from_rgb(45, 115, 220),
            summary_push_idle_bg: egui::Color32::from_rgb(30, 36, 48),
            summary_push_idle_text: egui::Color32::from_rgb(180, 195, 215),
            summary_push_idle_border: egui::Color32::from_rgb(48, 58, 78),

            section_staged_text: egui::Color32::from_rgb(130, 215, 160),
            section_staged_badge_bg: egui::Color32::from_rgb(25, 55, 38),
            section_staged_badge_text: egui::Color32::from_rgb(140, 225, 170),
            section_staged_row_bg: egui::Color32::from_rgb(34, 48, 42),

            section_unstaged_text: egui::Color32::from_rgb(140, 185, 235),
            section_unstaged_badge_bg: egui::Color32::from_rgb(28, 42, 62),
            section_unstaged_badge_text: egui::Color32::from_rgb(150, 195, 245),
            section_unstaged_row_bg: egui::Color32::from_rgb(32, 42, 58),

            section_untracked_text: egui::Color32::from_rgb(240, 190, 80),
            section_untracked_badge_bg: egui::Color32::from_rgb(55, 42, 18),
            section_untracked_badge_text: egui::Color32::from_rgb(250, 195, 80),
            section_untracked_row_bg: egui::Color32::from_rgb(46, 38, 22),

            diff_tab_active_bg: egui::Color32::from_rgb(38, 48, 68),
            diff_tab_active_text: egui::Color32::WHITE,
            wrap_active_bg: egui::Color32::from_rgb(26, 48, 34),
            wrap_active_text: egui::Color32::from_rgb(140, 230, 160),

            char_count_empty: egui::Color32::from_rgb(120, 130, 145),
            char_count_ok: egui::Color32::from_rgb(110, 190, 140),
            char_count_warn: egui::Color32::from_rgb(240, 170, 70),

            commit_btn_bg: egui::Color32::from_rgb(35, 120, 75),
            commit_btn_text: egui::Color32::WHITE,
            commit_btn_disabled_bg: egui::Color32::from_rgb(35, 120, 75),
            commit_btn_disabled_text: egui::Color32::WHITE,

            push_btn_bg: egui::Color32::from_rgb(32, 85, 170),
            push_btn_text: egui::Color32::WHITE,

            stage_gen_btn_bg: egui::Color32::from_rgb(35, 75, 125),
            stage_gen_btn_text: egui::Color32::from_rgb(215, 235, 255),

            gen_btn_bg: egui::Color32::from_rgb(65, 45, 115),
            gen_btn_text: egui::Color32::from_rgb(235, 230, 255),
            gen_btn_disabled_bg: egui::Color32::from_rgb(65, 45, 115),
            gen_btn_disabled_text: egui::Color32::from_rgb(235, 230, 255),

            copy_btn_bg: egui::Color32::from_rgb(38, 46, 62),
            copy_btn_text: egui::Color32::from_rgb(220, 230, 250),
            copy_btn_copied_bg: egui::Color32::from_rgb(25, 60, 40),
            copy_btn_copied_text: egui::Color32::from_rgb(130, 230, 160),
        }
    }

    pub(super) fn light() -> Self {
        Self {
            panel_bg: egui::Color32::from_rgb(246, 248, 252),
            card_bg: egui::Color32::from_rgb(240, 243, 248),
            card_border: egui::Color32::from_rgb(215, 222, 234),
            strip_bg: egui::Color32::from_rgb(236, 240, 247),
            strip_border: egui::Color32::from_rgb(212, 220, 232),
            modal_card_bg: egui::Color32::from_rgb(240, 243, 248),
            modal_card_border: egui::Color32::from_rgb(215, 222, 234),

            title_text: egui::Color32::from_rgb(24, 30, 44),
            heading_text: egui::Color32::from_rgb(28, 35, 50),
            muted_text: egui::Color32::from_rgb(95, 105, 125),
            status_text: egui::Color32::from_rgb(75, 85, 105),
            link_text: egui::Color32::from_rgb(25, 95, 175),

            badge_bg: egui::Color32::from_rgb(224, 230, 240),
            badge_text: egui::Color32::from_rgb(85, 95, 115),

            secondary_btn_bg: egui::Color32::from_rgb(222, 234, 252),
            secondary_btn_text: egui::Color32::from_rgb(24, 78, 165),
            secondary_btn_border: egui::Color32::from_rgb(185, 208, 242),

            tab_selected_bg: egui::Color32::from_rgb(255, 255, 255),
            tab_selected_border: egui::Color32::from_rgb(135, 170, 225),
            tab_selected_text: egui::Color32::from_rgb(20, 28, 42),
            tab_selected_count_bg: egui::Color32::from_rgb(220, 234, 252),
            tab_selected_count_text: egui::Color32::from_rgb(25, 85, 175),

            tab_idle_bg: egui::Color32::from_rgb(228, 233, 242),
            tab_idle_border: egui::Color32::from_rgb(205, 213, 226),
            tab_idle_text: egui::Color32::from_rgb(80, 90, 110),
            tab_idle_count_bg: egui::Color32::from_rgb(212, 220, 234),
            tab_idle_count_text: egui::Color32::from_rgb(75, 88, 110),

            primary_btn_bg: egui::Color32::from_rgb(30, 105, 210),
            primary_btn_text: egui::Color32::WHITE,

            summary_path_text: egui::Color32::from_rgb(80, 90, 110),
            summary_branch_text: egui::Color32::from_rgb(20, 95, 175),
            summary_staged_text: egui::Color32::from_rgb(25, 125, 55),
            summary_idle_text: egui::Color32::from_rgb(120, 130, 150),
            summary_push_active_border: egui::Color32::from_rgb(25, 95, 185),
            summary_push_idle_bg: egui::Color32::from_rgb(225, 230, 240),
            summary_push_idle_text: egui::Color32::from_rgb(50, 60, 80),
            summary_push_idle_border: egui::Color32::from_rgb(195, 205, 220),

            section_staged_text: egui::Color32::from_rgb(25, 125, 55),
            section_staged_badge_bg: egui::Color32::from_rgb(220, 245, 225),
            section_staged_badge_text: egui::Color32::from_rgb(25, 125, 55),
            section_staged_row_bg: egui::Color32::from_rgb(222, 232, 248),

            section_unstaged_text: egui::Color32::from_rgb(25, 95, 175),
            section_unstaged_badge_bg: egui::Color32::from_rgb(220, 235, 252),
            section_unstaged_badge_text: egui::Color32::from_rgb(25, 95, 175),
            section_unstaged_row_bg: egui::Color32::from_rgb(222, 232, 248),

            section_untracked_text: egui::Color32::from_rgb(180, 110, 20),
            section_untracked_badge_bg: egui::Color32::from_rgb(254, 244, 222),
            section_untracked_badge_text: egui::Color32::from_rgb(180, 110, 20),
            section_untracked_row_bg: egui::Color32::from_rgb(222, 232, 248),

            diff_tab_active_bg: egui::Color32::from_rgb(220, 228, 242),
            diff_tab_active_text: egui::Color32::from_rgb(20, 25, 35),
            wrap_active_bg: egui::Color32::from_rgb(225, 245, 225),
            wrap_active_text: egui::Color32::from_rgb(25, 125, 45),

            char_count_empty: egui::Color32::from_rgb(110, 120, 138),
            char_count_ok: egui::Color32::from_rgb(25, 135, 65),
            char_count_warn: egui::Color32::from_rgb(195, 110, 15),

            commit_btn_bg: egui::Color32::from_rgb(32, 142, 78),
            commit_btn_text: egui::Color32::WHITE,
            commit_btn_disabled_bg: egui::Color32::from_rgb(224, 234, 228),
            commit_btn_disabled_text: egui::Color32::from_rgb(125, 145, 133),

            push_btn_bg: egui::Color32::from_rgb(30, 105, 210),
            push_btn_text: egui::Color32::WHITE,

            stage_gen_btn_bg: egui::Color32::from_rgb(30, 105, 200),
            stage_gen_btn_text: egui::Color32::WHITE,

            gen_btn_bg: egui::Color32::from_rgb(95, 65, 185),
            gen_btn_text: egui::Color32::WHITE,
            gen_btn_disabled_bg: egui::Color32::from_rgb(230, 228, 240),
            gen_btn_disabled_text: egui::Color32::from_rgb(135, 130, 160),

            copy_btn_bg: egui::Color32::from_rgb(232, 236, 244),
            copy_btn_text: egui::Color32::from_rgb(35, 45, 65),
            copy_btn_copied_bg: egui::Color32::from_rgb(220, 245, 225),
            copy_btn_copied_text: egui::Color32::from_rgb(25, 125, 55),
        }
    }
}

pub(super) fn build_visuals(light_mode: bool) -> egui::Visuals {
    if light_mode {
        let mut v = egui::Visuals::light();
        v.panel_fill = egui::Color32::from_rgb(246, 248, 252);
        v.window_fill = egui::Color32::from_rgb(255, 255, 255);
        v.faint_bg_color = egui::Color32::from_rgb(238, 241, 247);
        v.extreme_bg_color = egui::Color32::from_rgb(255, 255, 255);

        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(240, 243, 248);
        v.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(215, 222, 234));
        v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(232, 236, 244);
        v.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(205, 212, 225));
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(218, 225, 238);
        v.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(175, 190, 215));
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

        v.widgets.active.bg_fill = egui::Color32::from_rgb(205, 215, 232);
        v.widgets.active.corner_radius = egui::CornerRadius::same(6);

        v.selection.bg_fill = egui::Color32::from_rgb(195, 220, 255);
        v.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 145, 220));
        v.window_corner_radius = egui::CornerRadius::same(10);
        v.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(205, 214, 228));
        v
    } else {
        let mut v = egui::Visuals::dark();
        v.panel_fill = egui::Color32::from_rgb(17, 19, 24);
        v.window_fill = egui::Color32::from_rgb(23, 26, 33);
        v.faint_bg_color = egui::Color32::from_rgb(29, 33, 42);
        v.extreme_bg_color = egui::Color32::from_rgb(13, 15, 19);

        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(26, 30, 39);
        v.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(42, 48, 62));
        v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(31, 36, 47);
        v.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 56, 73));
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 52, 68);
        v.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(72, 85, 110));
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

        v.widgets.active.bg_fill = egui::Color32::from_rgb(52, 62, 82);
        v.widgets.active.corner_radius = egui::CornerRadius::same(6);

        v.selection.bg_fill = egui::Color32::from_rgb(36, 72, 120);
        v.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(60, 115, 185));
        v.window_corner_radius = egui::CornerRadius::same(10);
        v.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 56, 73));
        v
    }
}
