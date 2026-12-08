use super::*;
pub const MINT: Color32 = Color32::from_rgb(131, 244, 198);
pub const ICE: Color32 = Color32::from_rgb(129, 201, 255);
pub fn logo() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/mark.png"))
        .expect("bundled app icon")
}
pub fn texture(ctx: &Context) -> TextureHandle {
    let m = logo();
    ctx.load_texture(
        "exchange-mark",
        ColorImage::from_rgba_unmultiplied([m.width as usize, m.height as usize], &m.rgba),
        TextureOptions::LINEAR,
    )
}
fn line(p: &Painter, o: Pos2, points: &[[f32; 2]], color: Color32, w: f32) {
    p.add(Shape::line(
        points.iter().map(|a| o + vec2(a[0], a[1])).collect(),
        Stroke::new(w, color),
    ));
}
pub fn nav(ui: &mut Ui, page: Page, title: &str, selected: bool) -> bool {
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::click());
    res.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            title,
        )
    });
    let p = ui.painter();
    let c = if selected { MINT } else { MUTED };
    let o = rect.left_center() + vec2(13., -9.);
    if selected || res.hovered() || res.has_focus() {
        p.rect_filled(
            rect,
            7,
            if selected {
                Color32::from_rgb(34, 63, 61)
            } else {
                PANEL
            },
        );
    }
    if selected {
        p.rect_filled(
            Rect::from_min_size(rect.left_center() + vec2(0., -8.), vec2(3., 16.)),
            2,
            MINT,
        );
    }
    let s = Stroke::new(1.5, c);
    match page {
        Page::Workspace => {
            line(p, o, &[[1., 6.], [14., 6.], [11., 3.]], c, 1.6);
            line(p, o, &[[16., 12.], [3., 12.], [6., 15.]], c, 1.6);
        }
        Page::Jobs => {
            line(
                p,
                o,
                &[
                    [1., 5.],
                    [6., 5.],
                    [8., 7.],
                    [16., 7.],
                    [16., 15.],
                    [1., 15.],
                    [1., 5.],
                ],
                c,
                1.5,
            );
        }
        Page::Schedules => {
            p.rect_stroke(
                Rect::from_min_size(o + vec2(1., 4.), vec2(15., 12.)),
                2,
                s,
                StrokeKind::Inside,
            );
            line(p, o, &[[2., 8.], [15., 8.]], c, 1.3);
            for x in [5., 12.] {
                line(p, o, &[[x, 2.], [x, 6.]], c, 1.5);
            }
        }
        Page::History => {
            p.circle_stroke(o + vec2(9., 9.), 7., s);
            line(p, o, &[[9., 4.], [9., 9.], [13., 11.]], c, 1.5);
        }
        Page::Guide => {
            line(
                p,
                o,
                &[
                    [2., 3.],
                    [7., 3.],
                    [9., 5.],
                    [11., 3.],
                    [16., 3.],
                    [16., 15.],
                    [11., 15.],
                    [9., 17.],
                    [7., 15.],
                    [2., 15.],
                    [2., 3.],
                ],
                c,
                1.4,
            );
            line(p, o, &[[9., 5.], [9., 16.]], c, 1.2);
        }
    }
    p.text(
        rect.left_center() + vec2(42., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.),
        if selected { TEXT } else { MUTED },
    );
    res.clicked()
}
pub fn hero(ui: &mut Ui) {
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::hover());
    res.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Label,
            true,
            "Folder sync. Compare two folders and review each change.",
        )
    });
    let p = ui.painter_at(rect);
    let base = Color32::from_rgb(24, 47, 50);
    p.rect_filled(rect, 10, base);
    p.rect_stroke(
        rect,
        10,
        Stroke::new(1., Color32::from_rgb(42, 72, 73)),
        StrokeKind::Inside,
    );
    let o = rect.left_top() + vec2(17., 13.);
    p.text(
        o,
        Align2::LEFT_TOP,
        "WORKSPACE     /     01",
        FontId::monospace(10.),
        MINT,
    );
    p.text(
        o + vec2(0., 18.),
        Align2::LEFT_TOP,
        "Folder sync",
        FontId::proportional(31.),
        TEXT,
    );
    p.text(
        o + vec2(0., 57.),
        Align2::LEFT_TOP,
        "Compare two folders and review each change.",
        FontId::proportional(13.),
        MUTED,
    );
    if rect.width() > 490. {
        let clip = Rect::from_min_max(
            pos2(rect.right() - 190., rect.top() + 2.),
            rect.max - vec2(3., 2.),
        );
        let p = p.with_clip_rect(clip);
        let o = pos2(rect.right() - 181., rect.top());
        for y in (10..94).step_by(13) {
            for x in (4..183).step_by(13) {
                p.circle_filled(
                    o + vec2(x as f32, y as f32),
                    0.85,
                    Color32::from_rgb(54, 85, 84),
                );
            }
        }
        for (y, col) in [(27., MINT), (58., ICE)] {
            let pts = if y < 40. {
                vec![
                    [6., y + 22.],
                    [35., y + 22.],
                    [57., y],
                    [118., y],
                    [136., y - 17.],
                    [172., y - 17.],
                ]
            } else {
                vec![
                    [17., y + 23.],
                    [60., y + 23.],
                    [83., y],
                    [135., y],
                    [152., y - 17.],
                    [176., y - 17.],
                ]
            };
            line(&p, o, &pts, col, 1.5);
            for idx in [0, 3, 5] {
                let [x, z] = pts[idx];
                p.circle_filled(o + vec2(x, z), 3.5, base);
                p.circle_stroke(o + vec2(x, z), 3.5, Stroke::new(1.5, col));
            }
        }
    }
}
pub fn pair_badge(ui: &mut Ui, left: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(28., 26.), Sense::hover());
    let (fill, col) = if left {
        (Color32::from_rgb(36, 70, 63), MINT)
    } else {
        (Color32::from_rgb(36, 57, 76), ICE)
    };
    ui.painter().rect_filled(r, 6, fill);
    let o = r.min + vec2(5., 4.);
    line(
        ui.painter(),
        o,
        &[
            [1., 5.],
            [6., 5.],
            [8., 7.],
            [16., 7.],
            [16., 15.],
            [1., 15.],
            [1., 5.],
        ],
        col,
        1.5,
    );
}
pub fn empty_preview(ui: &mut Ui) {
    ui.add_space(6.);
    Frame::new()
        .fill(Color32::from_rgb(24, 34, 41))
        .corner_radius(8)
        .stroke(Stroke::new(1., LINE))
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(52., 44.), Sense::hover());
                let p = ui.painter();
                for (dx, dy, col) in [(3., 2., ICE), (15., 10., MINT)] {
                    let a = r.min + vec2(dx, dy);
                    p.rect(
                        Rect::from_min_size(a, vec2(25., 30.)),
                        4,
                        BG,
                        Stroke::new(1.5, col),
                        StrokeKind::Inside,
                    );
                    for y in [11., 17.] {
                        line(p, a, &[[6., y], [18., y]], col, 1.);
                    }
                }
                ui.vertical(|ui| {
                    ui.strong("No comparison yet");
                    ui.label(muted("Choose your folders, then select Compare folders."));
                });
            });
        });
}

pub fn chip(ui: &mut Ui, text: &str, tone: Color32, fill: Color32) {
    Frame::new()
        .fill(fill)
        .corner_radius(5)
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.add(Label::new(RichText::new(text).size(12.).color(tone)).truncate());
        });
}
pub fn action_cell(ui: &mut Ui, width: f32, action: Action) {
    let (tone, fill) = match action {
        Action::ToRight => (MINT, Color32::from_rgb(28, 55, 48)),
        Action::ToLeft => (ICE, Color32::from_rgb(32, 49, 62)),
        Action::ArchiveLeft | Action::ArchiveRight => (AMBER, Color32::from_rgb(55, 45, 33)),
        Action::Conflict => (
            Color32::from_rgb(255, 169, 167),
            Color32::from_rgb(64, 39, 43),
        ),
    };
    ui.allocate_ui_with_layout(
        vec2(width, 24.),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            chip(ui, action.label(), tone, fill);
        },
    );
}
