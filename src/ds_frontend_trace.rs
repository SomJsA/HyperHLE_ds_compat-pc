//! Opt-in ordering trace for the original Dead Space frontend. No UI state is
//! changed: checked ARM PUSH/POP instructions are executed after each event.
//! The default guard suppresses at most one draw in each handoff window:
//! layout construction -> animation start, and the first draw after an entry
//! animation starts. This covers the Android/PC cases where the completed
//! layout can be presented before the animator's first visible update.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use crate::{
    abi::GuestFunction,
    cpu::Cpu,
    ds_frontend_layout::{visible_card_rect, ChapterCardScale, Rect},
    mem::{ConstVoidPtr, MutPtr},
    Environment,
};

mod language_table;

const BKPT: u32 = 0xe120_0070;
const CHAPTER_TOUCH_DOWN: u32 = 0x001e_34cc;
const CHAPTER_TOUCH_MOVE: u32 = 0x001e_368c;
const CHAPTER_TOUCH_UP: u32 = 0x001e_3868;
const CHAPTER_TOUCH_RETURN: u32 = 0x001e_39d0;
const CHAPTER_WINDOW_VTABLE: u32 = 0x00a8_49c8;
const CHAPTER_PANEL_VTABLE: u32 = 0x00a8_46a8;
const CHAPTER_ITEM_VTABLE: u32 = 0x00a8_4418;
const CHAPTER_PANEL_DRAW_FN: u32 = 0x001d_b258;
const CHAPTER_DRAW_PANEL: u32 = 0x001e_5a4c;
const CHAPTER_DRAW_SLOT_RECT: u32 = 0x001d_b2e4;
const CHAPTER_RENDER_BOUNDS_SITES: &[(u32, u32)] = &[
    (CHAPTER_DRAW_PANEL, 0xe12f_ff3c),     // BLX ip
    (CHAPTER_DRAW_SLOT_RECT, 0xed9d_0a06), // VLDR s0,[sp,#0x18]
];
// 1.3.34 SurvivalWindow and SurvivalPanel use the same clip and active-rect
// calling convention as ChapterSelect. The pages and dispatch remain separate.
const SURVIVAL_DRAW_PANEL: u32 = 0x001e_6770;
const SURVIVAL_DRAW_SLOT_RECT: u32 = 0x001d_a1d8;
const SURVIVAL_PANEL_DRAW_FN: u32 = 0x001d_a14c;
const SURVIVAL_WINDOW_VTABLE: u32 = 0x00a8_4a08;
const SURVIVAL_PANEL_VTABLE: u32 = 0x00a8_45d8;
const SURVIVAL_ITEM_VTABLE: u32 = 0x00a8_43c8;
const SURVIVAL_RENDER_BOUNDS_SITES: &[(u32, u32)] = &[
    (SURVIVAL_DRAW_PANEL, 0xe12f_ff3c),
    (SURVIVAL_DRAW_SLOT_RECT, 0xed9d_0a06),
];
const SURVIVAL_DRAW_CHECKS: &[(u32, u32)] = &[
    (0x001e_6710, 0xebff_e40d), // GetWindowRect into r8
    (0x001e_674c, 0xe591_c018), // Draw virtual slot
    (0x001d_a1d4, 0xeb00_18ab), // GetActiveRect into sp+0x10
    (0x001d_a1f4, 0xf200_bd0b), // Advance s22 by the item width
    (SURVIVAL_WINDOW_VTABLE + 0x18, 0x001e_66dc),
    (SURVIVAL_PANEL_VTABLE + 0x18, SURVIVAL_PANEL_DRAW_FN),
    (SURVIVAL_ITEM_VTABLE + 0x2c, 0x001d_66e4),
];
const LOADING_SUBDRAW: u32 = 0x0057_720c;
const LOADING_SUBDRAW_CALL: u32 = 0xebfc_c824;
const CURRENT_SITES: &[(u32, u32, &str)] = &[
    (0x001b_22d4, 0xe92d_40f0, "layout.begin"),
    (0x001b_83d8, 0xe8bd_80f0, "layout.end"),
    (0x002d_a6e8, 0xe92d_4090, "anim.begin"),
    (0x002d_a728, 0xe8bd_8090, "anim.end"),
    (0x001b_d604, 0xe92d_40f0, "draw"),
    (0x001b_8648, 0xe92d_40f0, "state.begin"),
    (0x002f_e080, 0xe92d_40b0, "difficulty.update"),
    (0x002c_1174, 0xe92d_40f0, "widget.draw"),
    // The registration Popup embedded in LayerMainMenu uses the Renderer
    // overload, rather than the SpriteGraphics overload used by HUD dialogs.
    // Observe both drawing owners so its native buttons receive input too.
    (0x002c_19f4, 0xe92d_40f0, "widget.draw"),
    (0x0026_af84, 0xe92d_40f0, "loading.draw"),
    (CHAPTER_TOUCH_DOWN, 0xe1a0_4000, "chapter-card.touch"),
    (CHAPTER_TOUCH_MOVE, 0xe1a0_4000, "chapter-card.touch"),
    (CHAPTER_TOUCH_UP, 0xe1a0_4000, "chapter-card.touch"),
    (CHAPTER_TOUCH_RETURN, 0xe1a0_0006, "chapter-card.touch"),
    // im::layout::SubLayout::Draw calls Layout::Draw with its x in r3.
    (LOADING_SUBDRAW, LOADING_SUBDRAW_CALL, "loading.subdraw"),
];

// The 1.3.11 iPad/world pair has the same frontend object layout as the
// shipped 1.3.34 build, but its text segment moved. Keep a separate table so
// a future IPA can never accidentally receive the current breakpoints.
const IPAD1311_SITES: &[(u32, u32, &str)] = &[
    // The iPad 1.3.11 layout/animation symbols are mapped, but their
    // handoff ABI is not yet proven at runtime. Keep those breakpoints out of
    // the first profile until an A/B trace confirms the stack contract.
    (0x0019_4ea0, 0xe92d_40f0, "draw"),
    (0x0019_04e8, 0xe92d_40f0, "state.begin"),
    (0x002c_b000, 0xe92d_40b0, "difficulty.update"),
    (0x0024_60f0, 0xe92d_40f0, "loading.draw"),
];

struct ChapterTouch {
    thread: usize,
    frame_sp: u32,
    ordinate: u32,
    original: u32,
}

struct CardsDraw {
    item_vtable: u32,
    window: u32,
    panel: u32,
    page: u32,
    frame: u64,
    thread: usize,
    clip: Rect,
    columns: usize,
    cards: [Option<(u32, Rect)>; 17],
}

#[derive(Default)]
pub(crate) struct State {
    text_table: language_table::Cache,
    checked: bool,
    armed: bool,
    legacy_loading_draw: Option<u32>,
    legacy_widget_draws: Option<[u32; 2]>,
    trace_enabled: bool,
    trace_draw: bool,
    guard_enabled: bool,
    layout_guard_pending: bool,
    skip_next_draw: bool,
    guard_logged: bool,
    frame: u64,
    serial: u64,
    layouts: Vec<(u32, u32)>,
    animations: Vec<(u32, u32)>,
    chapter_touch: Option<ChapterTouch>,
    chapter_arrow_gesture: Option<u32>,
    chapter_card_geometry_armed: bool,
    chapter_render_bounds_armed: bool,
    survival_render_bounds_armed: bool,
    cards_draw: Option<CardsDraw>,
}

fn word(env: &Environment, a: u32) -> Option<u32> {
    let b = env.mem.get_bytes_fallible(ConstVoidPtr::from_bits(a), 4)?;
    Some(u32::from_le_bytes(b.try_into().ok()?))
}

pub(crate) fn chapter_card_scale(env: &Environment, window: u32) -> Option<ChapterCardScale> {
    if !env.framework_state.opengles.ds_frontend_trace.chapter_card_geometry_armed
        || word(env, window) != Some(CHAPTER_WINDOW_VTABLE)
    {
        return None;
    }
    ChapterCardScale::for_window(env)
}

pub(crate) fn uses_rendered_chapter_cards(env: &Environment) -> bool {
    env.framework_state.opengles.ds_frontend_trace.chapter_render_bounds_armed
}

pub(crate) fn uses_rendered_survival_cards(env: &Environment, window: u32) -> bool {
    env.framework_state.opengles.ds_frontend_trace.survival_render_bounds_armed
        && word(env, window) == Some(SURVIVAL_WINDOW_VTABLE)
}

pub(crate) fn card_bounds(
    env: &Environment,
    window: u32,
    page: u32,
    index: usize,
    widget: u32,
) -> Option<Rect> {
    let state = &env.framework_state.opengles.ds_frontend_trace;
    let draw = state.cards_draw.as_ref()?;
    draw.bounds(state.frame, window, page, index, widget)
}

impl CardsDraw {
    fn bounds(&self, frame: u64, window: u32, page: u32, index: usize, widget: u32) -> Option<Rect> {
        if self.window != window || self.page != page || frame.checked_sub(self.frame)? > 1 {
            return None;
        }
        let slot = index.checked_sub((page as usize).checked_mul(self.columns)?)?;
        let (drawn_widget, bounds) = *self.cards.get(..self.columns)?.get(slot)?.as_ref()?;
        (drawn_widget == widget).then_some(bounds)
    }
}

#[test]
fn loading_chain_tests_survival_bounds_exclude_preview_and_stale_frames() {
    let mut draw = CardsDraw {
        item_vtable: SURVIVAL_ITEM_VTABLE, window: 100, panel: 101,
        page: 1, frame: 4, thread: 1, clip: [0., 0., 480., 320.],
        columns: 2, cards: [None; 17],
    };
    let bounds = [85., 84., 155., 170.];
    draw.cards[0] = Some((202, bounds));
    draw.cards[1] = Some((203, [240., 84., 155., 170.]));
    assert_eq!(draw.bounds(5, 100, 1, 2, 202), Some(bounds));
    assert_eq!(draw.bounds(4, 100, 1, 3, 203).unwrap()[0], 240.);
    for args in [(6, 100, 1, 2, 202), (4, 100, 1, 4, 202), (4, 100, 1, 2, 203),
                 (4, 100, 0, 0, 202), (4, 101, 1, 2, 202)] {
        assert_eq!(draw.bounds(args.0, args.1, args.2, args.3, args.4), None);
    }
}

fn read_rect(env: &Environment, ptr: u32) -> Option<Rect> {
    let bytes = env.mem.get_bytes_fallible(ConstVoidPtr::from_bits(ptr), 16)?;
    Some(std::array::from_fn(|i| {
        f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
    }))
}

fn begin_cards_draw(env: &mut Environment, window: u32, panel: u32, clip: u32, survival: bool) {
    let (window_vtable, panel_vtable, item_vtable) = if survival {
        (SURVIVAL_WINDOW_VTABLE, SURVIVAL_PANEL_VTABLE, SURVIVAL_ITEM_VTABLE)
    } else {
        (CHAPTER_WINDOW_VTABLE, CHAPTER_PANEL_VTABLE, CHAPTER_ITEM_VTABLE)
    };
    if word(env, window) != Some(window_vtable)
        || word(env, window.wrapping_add(0x70)) != Some(panel)
        || word(env, panel) != Some(panel_vtable)
    {
        return;
    }
    let (Some(page), Some(clip)) = (word(env, window + 0xa8).filter(|&page| page < 32), read_rect(env, clip)) else {
        return;
    };
    let columns = env.framework_state.opengles.ds_chapter_page
        .filter(|plan| !survival && word(env, window + 0xa4) == Some(plan.stride()))
        .map_or(2, |page| page.columns as usize);
    let state = &mut env.framework_state.opengles.ds_frontend_trace;
    state.cards_draw = Some(CardsDraw {
        item_vtable,
        window,
        panel,
        page,
        frame: state.frame,
        thread: env.current_thread,
        clip,
        columns,
        cards: [None; 17],
    });
}

fn record_card_slot(
    env: &mut Environment,
    panel: u32,
    index: u32,
    rect_ptr: u32,
    origin: [f32; 2],
) {
    let state = &env.framework_state.opengles.ds_frontend_trace;
    let Some(draw) = state.cards_draw.as_ref() else { return };
    if draw.panel != panel || draw.thread != env.current_thread || draw.frame != state.frame {
        return;
    }
    let Some(slot) = index.checked_sub(draw.page * draw.columns as u32)
        .filter(|&slot| slot < draw.columns as u32) else { return };
    let Some(widget) = word(env, panel + 0x60)
        .and_then(|items| items.checked_add(index * 8))
        .and_then(|item| word(env, item))
        .filter(|&widget| word(env, widget) == Some(draw.item_vtable)) else { return };
    let Some(rect) = read_rect(env, rect_ptr)
        .and_then(|rect| visible_card_rect(origin, rect, draw.clip)) else { return };

    env.framework_state.opengles.ds_frontend_trace.cards_draw.as_mut().unwrap().cards
        [slot as usize] = Some((widget, rect));
}

fn replay_call(env: &mut Environment, pc: u32, instruction: u32) {
    let delta = (((instruction << 8) as i32) >> 6) as u32;
    let target = pc.wrapping_add(8).wrapping_add(delta);
    env.cpu.regs_mut()[Cpu::LR] = pc.wrapping_add(4);
    env.cpu.branch(GuestFunction::from_addr_with_thumb_bit(target));
}

fn adjust_chapter_card_touch(env: &mut Environment, pc: u32) {
    let regs = *env.cpu.regs();
    let thread = env.current_thread;
    let frame_sp = regs[Cpu::SP];
    if pc == CHAPTER_TOUCH_RETURN {
        let touch = &mut env.framework_state.opengles.ds_frontend_trace.chapter_touch;
        if let Some(touch) = touch.take_if(|touch| (touch.thread, touch.frame_sp) == (thread, frame_sp)) {
            env.mem.write(MutPtr::<u32>::from_bits(touch.ordinate), touch.original);
        }
        env.cpu.regs_mut()[0] = regs[6]; // MOV r0,r6
        env.cpu.regs_mut()[Cpu::PC] = pc + 4;
        return;
    }

    // The ChapterSelectWindow covers both cards and may overlap a paging
    // arrow. Leave that gesture to the parent WidgetHandler, including the
    // release, so an arrow cannot also activate the current chapter.
    let window = regs[5];
    let event = regs[0];
    if word(env, window) == Some(CHAPTER_WINDOW_VTABLE)
        && word(env, event.wrapping_add(0x10)) == Some(0)
    {
        let guest = &mut env.framework_state.opengles.ds_frontend_trace;
        let mut arrow = guest.chapter_arrow_gesture == Some(window);
        if pc == CHAPTER_TOUCH_DOWN {
            arrow = word(env, event.wrapping_add(8)).zip(word(env, event.wrapping_add(0xc)))
                .is_some_and(|(x, y)| {
                    crate::ds_frontend_controller::chapter_arrow_hit(env, window, x as i32, y as i32)
                });
            env.framework_state.opengles.ds_frontend_trace.chapter_arrow_gesture =
                arrow.then_some(window);
        } else if pc == CHAPTER_TOUCH_UP && arrow {
            guest.chapter_arrow_gesture = None;
        }
        if arrow {
            env.cpu.regs_mut()[6] = 0;
            env.cpu.regs_mut()[Cpu::PC] = CHAPTER_TOUCH_RETURN;
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| log!("[DScard-geometry] paging arrow left to parent handler"));
            return;
        }
    }

    // These sites follow the successful TouchEvent cast. Restore the original
    // event before its synchronous caller or any later control sees it.
    env.cpu.regs_mut()[4] = regs[0]; // MOV r4,r0
    env.cpu.regs_mut()[Cpu::PC] = pc + 4;
    if env.framework_state.opengles.ds_frontend_trace.chapter_touch.is_some() {
        return;
    }
    let Some(scale) = chapter_card_scale(env, regs[5]) else { return };
    let Some(ordinate) = regs[0].checked_add(0x0c) else { return };
    let Some(original) = word(env, ordinate) else { return };
    let y = scale.native_y(original as i32);
    env.mem.write(MutPtr::<i32>::from_bits(ordinate), y);
    env.framework_state.opengles.ds_frontend_trace.chapter_touch = Some(ChapterTouch {
        thread, frame_sp, ordinate, original,
    });
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| log!("[DScard-geometry] chapter touch y={} -> {y}", original as i32));
}

/// 1.3.34 im::layout::Layout::SetId stores a UTF-32 id as begin/end at
/// Layout+0x14/+0x18. Fixed bounded compare, no heap allocation; used only
/// after the current-loading/widescreen fast gate.
fn layout_id_is(env: &Environment, layout: u32, want: &str) -> bool {
    if layout == 0 {
        return false;
    }
    let (Some(begin), Some(end)) = (
        word(env, layout.wrapping_add(0x14)),
        word(env, layout.wrapping_add(0x18)),
    ) else {
        return false;
    };
    let Some(diff) = end.checked_sub(begin) else {
        return false;
    };
    if diff % 4 != 0 || diff / 4 != want.chars().count() as u32 || diff / 4 > 32 {
        return false;
    }
    for (index, expected) in want.chars().enumerate() {
        let Some(actual) = word(env, begin.wrapping_add(index as u32 * 4)) else {
            return false;
        };
        if char::from_u32(actual) != Some(expected) {
            return false;
        }
    }
    true
}

fn reference_offset(env: &Environment) -> i32 {
    let native = crate::ds_arbitrary_aspect::canvas(env)
        .map(|(w, _)| w as i32)
        .unwrap_or(crate::ds_frontend_layout::WIDTH as i32);
    if native == crate::ds_frontend_layout::WIDTH as i32 {
        0
    } else {
        (native - crate::ds_frontend_layout::WIDTH as i32) / 2
    }
}

fn maybe_arm_loading_mask(env: &mut Environment) {
    if !cfg!(target_os = "windows")
        || !crate::ds_arbitrary_aspect::armed()
        || reference_offset(env) == 0
    {
        return;
    }
    if !matches!(
        crate::ds_frontend_profile::identify(env),
        Some(crate::ds_frontend_profile::Binary::Current134)
    ) {
        return;
    }
    if word(env, LOADING_SUBDRAW) == Some(LOADING_SUBDRAW_CALL) {
        env.mem.write(MutPtr::<u32>::from_bits(LOADING_SUBDRAW), BKPT);
        env.cpu.invalidate_cache_range(LOADING_SUBDRAW, 4);
    }
}

fn sites(binary: crate::ds_frontend_profile::Binary) -> &'static [(u32, u32, &'static str)] {
    match binary {
        crate::ds_frontend_profile::Binary::Current134 => CURRENT_SITES,
        crate::ds_frontend_profile::Binary::Ipad1311 => IPAD1311_SITES,
    }
}

fn preflight(env: &Environment, binary: crate::ds_frontend_profile::Binary) -> bool {
    let profile_sites = sites(binary);
    let common = match binary {
        crate::ds_frontend_profile::Binary::Current134 => [
            (0x001b_f25c, 0xe92d_40f0),
            (0x002f_e0f8, 0xe92d_40f0),
            (0x0019_4158, 0xe92d_40f0),
            (0x001e_0488, 0xe92d_40f0),
            (0x001d_0b80, 0xe92d_40f0),
        ],
        crate::ds_frontend_profile::Binary::Ipad1311 => [
            (0x0019_6b60, 0xe92d_40f0),
            (0x002c_b078, 0xe92d_40f0),
            (0x0017_13ec, 0xe92d_40f0),
            (0x001b_6ea0, 0xe92d_40f0),
            (0x001a_7a08, 0xe92d_40f0),
        ],
    };
    let mut ok = true;
    for &(a, expected, name) in profile_sites {
        let actual = word(env, a);
        if actual != Some(expected) {
            ok = false;
            echo!("[DSfrontend] preflight mismatch {} @ {a:#x}: expected {expected:#x}, got {:?}", name, actual);
        }
    }
    for &(a, expected) in &common {
        let actual = word(env, a);
        if actual != Some(expected) {
            ok = false;
            echo!("[DSfrontend] preflight mismatch common @ {a:#x}: expected {expected:#x}, got {:?}", actual);
        }
    }
    ok
}

fn prime_widget_focus(env: &mut Environment) {
    let Some(layout) = crate::ds_frontend_controller::legacy_focus_profile(env) else { return; };
    let draws = layout.draws;
    if !draws.iter().all(|&address| word(env, address) == Some(0xe92d_40f0)
        && word(env, address + 4) == Some(0xe28d_700c)) {
        return;
    }
    for address in draws {
        env.mem.write(MutPtr::<u32>::from_bits(address), BKPT);
        env.cpu.invalidate_cache_range(address, 4);
    }
    env.framework_state.opengles.ds_frontend_trace.legacy_widget_draws = Some(draws);
    crate::ds_frontend_controller::arm_legacy_focus();
    echo!("[DSlegacyFocus] original WidgetHandler draws armed");
}

fn replace_loading_footer(env: &mut Environment) {
    let Some(site) = crate::ds_frontend_controller::loading_footer_draw_site(env) else { return; };
    env.mem.write(MutPtr::<u32>::from_bits(site), 0xe1a0_0000);
    env.cpu.invalidate_cache_range(site, 4);
    crate::ds_frontend_controller::arm_loading_footer();
    echo!("[DSloadingUI] replaced native continue label at {site:#x}");
}

// Hook both the original call and its return. No recursive host guest
// calls: misses branch to the original implementation with its real LR.
fn prime_language_table(env: &mut Environment) {
    if std::env::var("TOUCHHLE_DS_REUSE_TEXT_TABLE").as_deref() == Ok("0") {
        return;
    }
    if !language_table::verified(&|a| word(env, a)) {
        echo!("[DStextTable] original code not recognized, retaining guest loader");
        return;
    }
    for pc in [language_table::LOAD, language_table::RETURN] {
        env.mem.write(MutPtr::<u32>::from_bits(pc), BKPT);
        env.cpu.invalidate_cache_range(pc, 4);
    }
    env.framework_state.opengles.ds_frontend_trace.text_table.armed = true;
    echo!("[DStextTable] verified Options return and original text loader");
}

fn text_table_breakpoint(env: &mut Environment, pc: u32) {
    let regs = *env.cpu.regs();
    let sp = regs[Cpu::SP];
    let thread = env.current_thread;
    let mut state = std::mem::take(&mut env.framework_state.opengles.ds_frontend_trace.text_table);
    let read = |a| word(env, a);
    let target = if pc == language_table::LOAD {
        let valid_args = regs[0] == regs[4] && sp.checked_add(0xb8) == Some(regs[1]);
        let hit = valid_args && state.begin(&read, sp, regs[7], regs[0], thread);
        if !valid_args {
            state = language_table::Cache::default();
            state.armed = true;
        }
        echo!("[DStextTable] frame={} action={} caller={:#x}",
            crate::window::DS_FRAME_COUNTER.load(Relaxed),
            if hit { "reuse" } else { "load" },
            regs[7].checked_add(4).and_then(read).unwrap_or_default());
        env.cpu.regs_mut()[Cpu::LR] = language_table::RETURN;
        if hit { language_table::RETURN } else { language_table::FUNCTION }
    } else {
        if let Some((language, entries)) = state.finish(&read, sp, regs[4], thread) {
            echo!("[DStextTable] live language={} entries={}",
                std::str::from_utf8(&language).unwrap_or("?"), entries);
        } else {
            echo!("[DStextTable] no verified live table, retaining guest loader");
        }
        // LDR r1,[sp,#0xb8] at the continuation of LoadStringTable.
        let r1 = env.mem.read(crate::mem::ConstPtr::<u32>::from_bits(sp.wrapping_add(0xb8)));
        env.cpu.regs_mut()[1] = r1;
        pc + 4
    };
    env.framework_state.opengles.ds_frontend_trace.text_table = state;
    env.cpu.branch(GuestFunction::from_addr_and_thumb_flag(target, false));
}

pub(crate) fn prime(env: &mut Environment) {
    if !env.framework_state.opengles.ds_frontend_trace.checked {
        env.framework_state.opengles.ds_frontend_trace.checked = true;
        // Publish whether this binary has a reverse-mapped native frontend.
        // The host-side menu pointer only serves the editions that do not.
        crate::window::DS_NATIVE_FRONTEND.store(
            crate::ds_frontend_profile::identify(env).is_some(),
            std::sync::atomic::Ordering::Relaxed,
        );
        crate::ds_frontend_controller::deactivate();
        let trace_enabled = std::env::var("TOUCHHLE_DS_FRONTEND_TRACE").as_deref() == Ok("1");
        let guard_enabled = std::env::var("TOUCHHLE_DS_FRONTEND_GUARD").as_deref() != Ok("0");
        let input_enabled = crate::ds_frontend_controller::configured();
        if !trace_enabled && !guard_enabled && !input_enabled {
            return;
        }
        let Some(binary) = crate::ds_frontend_profile::identify(env) else {
            if input_enabled { prime_widget_focus(env); }
            if let Some(draw) = crate::ds_frontend_controller::legacy_loading_draw_site(env) {
                env.mem.write(MutPtr::<u32>::from_bits(draw), BKPT);
                env.cpu.invalidate_cache_range(draw, 4);
                env.framework_state.opengles.ds_frontend_trace.legacy_loading_draw = Some(draw);
                echo!("[DSloadingUI] legacy input armed at {draw:#x}");
                if input_enabled { replace_loading_footer(env); }
                return;
            }
            echo!("[DSfrontend] unsupported binary; trace skipped");
            return;
        };
        let profile_sites = sites(binary);
        let current = binary == crate::ds_frontend_profile::Binary::Current134;
        let known = preflight(env, binary)
            && (!cfg!(target_os="windows") || !input_enabled || !current || crate::ds_frontend_controller::native_difficulty_verified(env))
            && (!cfg!(target_os="windows") || !input_enabled || !current || crate::ds_frontend_controller::native_modal_verified(env));
        if !known {
            echo!("[DSfrontend] unsupported binary; trace skipped");
            return;
        }
        if current {
            prime_language_table(env);
        }
        if input_enabled {
            crate::ds_frontend_controller::activate();
            prime_widget_focus(env);
        }
        let chapter_geometry = cfg!(target_os = "windows")
            && current
            && input_enabled
            && crate::ds_arbitrary_aspect::enabled()
            && env.options.host_screen_size.is_some();
        env.framework_state.opengles.ds_frontend_trace.chapter_card_geometry_armed = chapter_geometry;
        for &(a, _, event) in profile_sites {
            if event.starts_with("chapter-card.") && !chapter_geometry {
                continue;
            }
            if matches!(event,"widget.draw"|"loading.draw")&&(!cfg!(target_os="windows")||!input_enabled){continue;}
            if event == "loading.subdraw" {
                continue;
            }
            env.mem.write(MutPtr::<u32>::from_bits(a), BKPT);
            env.cpu.invalidate_cache_range(a, 4);
        }
        if chapter_geometry && CHAPTER_RENDER_BOUNDS_SITES
            .iter().all(|&(pc, opcode)| word(env, pc) == Some(opcode))
        {
            for &(pc, _) in CHAPTER_RENDER_BOUNDS_SITES {
                env.mem.write(MutPtr::<u32>::from_bits(pc), BKPT);
                env.cpu.invalidate_cache_range(pc, 4);
            }
            env.framework_state.opengles.ds_frontend_trace.chapter_render_bounds_armed = true;
        }
        if cfg!(target_os = "windows") && current && input_enabled
            && SURVIVAL_RENDER_BOUNDS_SITES.iter().chain(SURVIVAL_DRAW_CHECKS)
                .all(|&(pc, opcode)| word(env, pc) == Some(opcode))
        {
            for &(pc, _) in SURVIVAL_RENDER_BOUNDS_SITES {
                env.mem.write(MutPtr::<u32>::from_bits(pc), BKPT);
                env.cpu.invalidate_cache_range(pc, 4);
            }
            env.framework_state.opengles.ds_frontend_trace.survival_render_bounds_armed = true;
        }
        if cfg!(target_os="windows") && input_enabled {
            replace_loading_footer(env);
        }
        env.framework_state.opengles.ds_frontend_trace.trace_enabled = trace_enabled;
        env.framework_state.opengles.ds_frontend_trace.armed = true;
        env.framework_state.opengles.ds_frontend_trace.guard_enabled = guard_enabled;
        env.framework_state.opengles.ds_frontend_trace.trace_draw =
            std::env::var("TOUCHHLE_DS_FRONTEND_DRAW_TRACE").as_deref() == Ok("1");
        if trace_enabled {
            echo!("[DSfrontend] trace armed; original ARM instructions verified");
        }
        if guard_enabled {
            echo!("[DSfrontendGuard] enabled; layout/animation handoff draws masked");
        }
        if input_enabled {
            echo!("[DSfrontendInput] controller navigation armed");
        }
    }
}

pub(crate) fn present(env: &mut Environment) {
    // Presentation can run on a guest rendering thread between host input
    // polls. Menu freshness must advance there too, or a closed difficulty
    // page can keep blocking gameplay input indefinitely.
    crate::ds_frontend_controller::observe_frame(crate::window::DS_FRAME_COUNTER.load(std::sync::atomic::Ordering::Relaxed));
    prime(env);
    let state = &mut env.framework_state.opengles.ds_frontend_trace;
    if state.armed { state.frame += 1; }
    if crate::ds_frontend_controller::enabled() || crate::ds_frontend_controller::loading_active()
        || crate::ds_frontend_controller::has_legacy_focus() {
        // This is the one per-frame boundary that is present even when a
        // menu does not issue a color-buffer clear. Drain queued focus changes
        // and page requests here.
        crate::ds_frontend_controller::tick_native(env);
    }
    if cfg!(target_os = "windows") && (!crate::ds_frontend_controller::enabled()
        || crate::frameworks::store_kit::pc_offline_preview_requested())
    {
        crate::ds_frontend_controller::tick_offline_store(env);
    }
}

pub(crate) fn handle_breakpoint(env: &mut Environment) -> bool {
    let pc = env.cpu.regs()[Cpu::PC];
    let state = &env.framework_state.opengles.ds_frontend_trace;
    if state.legacy_widget_draws.is_some_and(|draws| draws.contains(&pc)) {
        crate::ds_frontend_controller::observe_legacy_focus(env, env.cpu.regs()[0]);
        crate::ds_frontend_controller::observe_ui_handler(env, env.cpu.regs()[0]);
        replay_stack_instruction(env, pc, 0xe92d_40f0);
        return true;
    }
    if state.legacy_loading_draw == Some(pc) {
        crate::ds_frontend_controller::observe_loading(env, env.cpu.regs()[0]);
        replay_stack_instruction(env, pc, crate::ds_frontend_controller::LOADING_DRAW_PUSH);
        return true;
    }
    if !state.armed { return false; }
    if state.text_table.armed && matches!(pc, language_table::LOAD | language_table::RETURN) {
        text_table_breakpoint(env, pc);
        return true;
    }
    let survival = state.survival_render_bounds_armed
        && matches!(pc, SURVIVAL_DRAW_PANEL | SURVIVAL_DRAW_SLOT_RECT);
    if survival || state.chapter_render_bounds_armed {
        if pc == CHAPTER_DRAW_PANEL || (survival && pc == SURVIVAL_DRAW_PANEL) {
            let regs = *env.cpu.regs();
            // At the original virtual panel draw, r8 points to the clip
            // already calculated by ScrollingWindow::GetWindowRect.
            let expected = if survival { SURVIVAL_PANEL_DRAW_FN } else { CHAPTER_PANEL_DRAW_FN };
            if regs[12] == expected {
                begin_cards_draw(env, regs[6], regs[0], regs[8], survival);
            }
            env.cpu.regs_mut()[Cpu::LR] = pc + 4;
            env.cpu.branch(GuestFunction::from_addr_with_thumb_bit(regs[12]));
            return true;
        }
        if pc == CHAPTER_DRAW_SLOT_RECT || (survival && pc == SURVIVAL_DRAW_SLOT_RECT) {
            let regs = *env.cpu.regs();
            let sp = regs[Cpu::SP];
            // Panel::Draw has already drawn this item and called its native
            // GetActiveRect into sp+0x10. s22/s20 hold the draw's x/y and r8
            // is the loop index advanced just before that call.
            let ext = env.cpu.extregs_mut();
            let origin = [f32::from_bits(ext[22]), f32::from_bits(ext[20])];
            if let Some(index) = regs[8].checked_sub(1) {
                record_card_slot(env, regs[6], index, sp.wrapping_add(0x10), origin);
            }
            let width = env.mem.read(crate::mem::ConstPtr::<u32>::from_bits(sp.wrapping_add(0x18)));
            env.cpu.extregs_mut()[0] = width;
            env.cpu.regs_mut()[Cpu::PC] = pc + 4;
            return true;
        }
    }
    let Some(binary) = crate::ds_frontend_profile::identify(env) else { return false; };
    let profile_sites = sites(binary);
    let Some(&(_, original, event)) = profile_sites.iter().find(|s| s.0 == pc) else { return false; };
    let owner = env.cpu.regs()[0];
    let arg = env.cpu.regs()[1];
    let caller = env.cpu.regs()[Cpu::LR];
    if event == "chapter-card.touch" {
        adjust_chapter_card_touch(env, pc);
        return true;
    }
    if event == "loading.subdraw" {
        let r0 = owner;
        if !crate::ds_frontend_controller::loading_active() {
            replay_call(env, pc, original);
            return true;
        }
        let entities = (
            word(env, r0).unwrap_or(0),
            word(env, r0.wrapping_add(4)).unwrap_or(0),
        );
        let owner_layer = crate::ds_frontend_controller::loading_layer_owner();
        let root = word(env, owner_layer.wrapping_add(0x44)).unwrap_or(0);
        let two_entities = entities.1.checked_sub(entities.0) == Some(16);
        if root == 0 || !two_entities || !layout_id_is(env, r0, "UI_LOADER_BG") {
            replay_call(env, pc, original);
            return true;
        }
        let offset = reference_offset(env);
        if offset == 0 {
            replay_call(env, pc, original);
            return true;
        }
        let x = f32::from_bits(env.cpu.regs()[3]);
        let shifted = x + offset as f32;
        env.cpu.regs_mut()[3] = shifted.to_bits();
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Relaxed) {
            echo!(
                "[DSloading-bg] layout={r0:#x} owner={owner_layer:#x} x={x} -> {shifted} offset={offset}",
            );
        }
        replay_call(env, pc, original);
        return true;
    }
    if event == "loading.draw" {
        crate::ds_frontend_controller::observe_loading(env,owner);
        maybe_arm_loading_mask(env);
    } else if event == "widget.draw" {
        crate::ds_frontend_controller::observe_ui_handler(env,owner);
    } else if event == "draw" {
        if let Some(page) = word(env, owner.saturating_add(0x50)) {
            crate::ds_frontend_controller::observe_menu(page);
            crate::ds_frontend_controller::observe_widgets(env, owner, page, false);
        }
    } else if event == "difficulty.update" {
        crate::ds_frontend_controller::observe_menu(7);
        crate::ds_frontend_controller::observe_widgets(env, owner, 7, true);
    }
    if event == "draw" {
        let state = &mut env.framework_state.opengles.ds_frontend_trace;
        if state.guard_enabled && (state.layout_guard_pending || state.skip_next_draw) {
            let layout_window = state.layout_guard_pending;
            state.layout_guard_pending = false;
            state.skip_next_draw = false;
            if !state.guard_logged {
                state.guard_logged = true;
                echo!(
                    "[DSfrontendGuard] masked first draw during {}",
                    if layout_window { "layout construction" } else { "entry-animation start" }
                );
            }
            // This is the function entry before the original PUSH executes, so
            // returning through LR leaves the stack and guest state untouched.
            env.cpu.branch(GuestFunction::from_addr_with_thumb_bit(caller));
            return true;
        }
    }
    let layer = match event {
        "layout.end" => env.framework_state.opengles.ds_frontend_trace.layouts.last().map(|s| s.0).unwrap_or(0),
        "anim.begin" | "anim.end" => env.framework_state.opengles.ds_frontend_trace.layouts.last().map(|s| s.0).unwrap_or(owner),
        _ => owner,
    };
    let read = |offset: u32| word(env, layer.saturating_add(offset)).unwrap_or(u32::MAX);
    let owner_state = word(env, owner.saturating_add(0x50)).unwrap_or(u32::MAX);
    let (menu_state, layout_state, elapsed, animator) = (read(0x50), read(0x140), read(0x144), read(0x148));
    let anim_time = word(env, animator.saturating_add(0x14)).unwrap_or(u32::MAX);
    let state = &mut env.framework_state.opengles.ds_frontend_trace;
    state.serial += 1;
    if state.trace_enabled && (!matches!(event, "draw" | "difficulty.update" | "widget.draw" | "loading.draw") || state.trace_draw) {
        echo!("[DSfrontend] n={} frame={} event={} this={:#x} arg={} lr={:#x} layer={:#x} state={} owner_state={} layout={} elapsed={} animator={:#x} anim_time={} layout_depth={} anim_depth={}",
            state.serial, state.frame, event, owner, arg, caller, layer, menu_state, owner_state, layout_state, elapsed, animator, anim_time, state.layouts.len(), state.animations.len());
    }
    match event {
        "layout.begin" => {
            if state.guard_enabled && matches!(arg, 0 | 1) {
                state.layout_guard_pending = true;
            }
            state.layouts.push((owner, arg));
        }
        "layout.end" => { state.layouts.pop(); },
        "anim.begin" => {
            if state.guard_enabled && arg == 0 {
                state.skip_next_draw = true;
            }
            state.animations.push((owner, arg));
        }
        "anim.end" => { state.animations.pop(); },
        // The frontend state machine passes the page id in r1. The offset
        // read above belongs to layout objects and is zero for this event.
        "state.begin" => crate::ds_frontend_controller::set_state(arg),
        _ => (),
    }
    replay_stack_instruction(env, pc, original);
    true
}

fn replay_stack_instruction(env: &mut Environment, pc: u32, original: u32) {
    // The intercepted instructions have no flag side effects. Preserve every
    // register and the ARM full-descending stack, including POP's PC exchange.
    let mask = original & 0xffff;
    let regs = *env.cpu.regs();
    let sp = regs[Cpu::SP];
    if original & 0x0010_0000 == 0 {
        let new_sp = sp.wrapping_sub(mask.count_ones() * 4);
        let mut address = new_sp;
        for r in 0..16 {
            if mask & (1 << r) != 0 {
                env.mem.write(MutPtr::<u32>::from_bits(address), regs[r]);
                address = address.wrapping_add(4);
            }
        }
        env.cpu.regs_mut()[Cpu::SP] = new_sp;
        env.cpu.regs_mut()[Cpu::PC] = pc + 4;
    } else {
        let mut address = sp;
        let mut return_to = pc + 4;
        for r in 0..16 {
            if mask & (1 << r) != 0 {
                let value = env.mem.read(crate::mem::ConstPtr::<u32>::from_bits(address));
                if r == Cpu::PC { return_to = value; } else { env.cpu.regs_mut()[r] = value; }
                address = address.wrapping_add(4);
            }
        }
        env.cpu.regs_mut()[Cpu::SP] = address;
        env.cpu.branch(GuestFunction::from_addr_with_thumb_bit(return_to));
    }
}
