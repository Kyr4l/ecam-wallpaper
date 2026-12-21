#!/usr/bin/env python3
"""Writes the Glareshield theme's files from one table of colours.

Run it after changing a colour or a shape: `python3 plasma/theme/make.py`.
Its output is kept in git, so building needs no Python.

Glareshield: the slate grey around ECAM's displays, framed keys whose strip
lights up, and ECAM's colours for text, focus and alerts.
"""
from pathlib import Path
from urllib.parse import quote

HERE = Path(__file__).resolve().parent

# The colours of ECAM (crates/ecam-core/src/palette.rs) and of the slate.
WHITE, GREY, DIM, TRACK = "#f1f4f5", "#9aa6ad", "#59656c", "#3a4750"
CYAN, GREEN, AMBER, RED = "#3fd8f5", "#2fe35b", "#ff9d26", "#ff4136"
DEEP, BODY, SIDE, HEAD, KEY, KEY_HOVER = "#0c1114", "#12181c", "#161e23", "#1c252b", "#232d34", "#2b3740"
# Breeze icons take their folder colour from this, so it must stand out on the slate.
SELECTED = "#1d7b8c"

ID = "io.github.kyr4l.ecam.glareshield"
STYLE = "ecam-glareshield"
SCHEME = "ECAMGlareshield"
DECORATION = "ECAM-Glareshield"
VERSION = "0.2.0"


def rgb(color: str) -> str:
    return ",".join(str(int(color[i:i + 2], 16)) for i in (1, 3, 5))


# --- The colour scheme, also used by the Plasma style ---------------------

def group(background, alternate, text=WHITE, inactive=GREY, focus=CYAN, hover=CYAN):
    return {
        "BackgroundAlternate": alternate, "BackgroundNormal": background,
        "DecorationFocus": focus, "DecorationHover": hover,
        "ForegroundActive": CYAN, "ForegroundInactive": inactive,
        "ForegroundLink": CYAN, "ForegroundVisited": "#7fb6ff",
        "ForegroundNegative": RED, "ForegroundNeutral": AMBER,
        "ForegroundPositive": GREEN, "ForegroundNormal": text,
    }


def scheme() -> str:
    groups = {
        "Colors:Button": group(KEY, KEY_HOVER),
        "Colors:Complementary": group(HEAD, SIDE),
        "Colors:Header": group(HEAD, SIDE),
        "Colors:Header][Inactive": group(SIDE, BODY),
        "Colors:Selection": group(SELECTED, "#18697a", text=WHITE, inactive=GREY),
        "Colors:Tooltip": group(HEAD, SIDE),
        "Colors:View": group(BODY, SIDE),
        "Colors:Window": group(SIDE, BODY),
    }
    lines = [
        "[ColorEffects:Disabled]", "Color=56,56,56", "ColorAmount=0", "ColorEffect=0",
        "ContrastAmount=0.65", "ContrastEffect=1", "IntensityAmount=0.1", "IntensityEffect=2", "",
        "[ColorEffects:Inactive]", "ChangeSelectionColor=true", f"Color={rgb(BODY)}", "ColorAmount=0.025",
        "ColorEffect=2", "ContrastAmount=0.1", "ContrastEffect=2", "Enable=false", "IntensityAmount=0",
        "IntensityEffect=0", "",
    ]
    for name, values in groups.items():
        lines.append(f"[{name}]")
        lines += [f"{key}={rgb(value)}" for key, value in sorted(values.items())]
        lines.append("")
    lines += [
        "[General]", f"ColorScheme={SCHEME}", "Name=ECAM Glareshield", "shadeSortColumn=true", "",
        "[KDE]", "contrast=4", "",
        "[WM]", f"activeBackground={rgb(HEAD)}", f"activeBlend={rgb(WHITE)}", f"activeForeground={rgb(WHITE)}",
        f"inactiveBackground={rgb(SIDE)}", f"inactiveBlend={rgb(GREY)}", f"inactiveForeground={rgb(GREY)}", "",
    ]
    return "\n".join(lines)


# --- Frames for the Plasma style ------------------------------------------

REGIONS = ["topleft", "top", "topright", "left", "center", "right", "bottomleft", "bottom", "bottomright"]


def frame(prefix: str, x0: float, y0: float, edges, paint, margins=None) -> str:
    """A frame of nine elements. `edges` are the widths of left, top, right
    and bottom; `paint(w, h)` gives the rectangles (x, y, w, h, colour) of a
    sample of the frame, which is cut into the nine parts. `margins` (left,
    top, right, bottom) keep what is inside that far from the outside; without
    them Plasma takes the edges, and thin edges make icons too large."""
    left, top, right, bottom = edges
    middle = 8
    width, height = left + middle + right, top + middle + bottom
    shapes = paint(width, height)
    columns = [(0, left), (left, left + middle), (left + middle, width)]
    rows = [(0, top), (top, top + middle), (top + middle, height)]
    out = []
    for i, name in enumerate(REGIONS):
        (cx0, cx1), (cy0, cy1) = columns[i % 3], rows[i // 3]
        if cx1 <= cx0 or cy1 <= cy0:
            continue
        element = f"{prefix}-{name}" if prefix else name
        parts = [f'<rect x="{x0 + cx0}" y="{y0 + cy0}" width="{cx1 - cx0}" height="{cy1 - cy0}" fill="#000000" fill-opacity="0"/>']
        for (x, y, w, h, color) in shapes:
            ix0, iy0 = max(x, cx0), max(y, cy0)
            ix1, iy1 = min(x + w, cx1), min(y + h, cy1)
            if ix1 > ix0 and iy1 > iy0:
                parts.append(f'<rect x="{x0 + ix0}" y="{y0 + iy0}" width="{ix1 - ix0}" height="{iy1 - iy0}" fill="{color}"/>')
        out.append(f'<g id="{element}">{"".join(parts)}</g>')
    if margins:
        for side, size in zip(("left", "top", "right", "bottom"), margins):
            element = f"{prefix}-hint-{side}-margin" if prefix else f"hint-{side}-margin"
            out.append(f'<rect id="{element}" x="{x0}" y="{y0}" width="{size}" height="{size}" fill="#000000" fill-opacity="0"/>')
    return "\n".join(out)


def bordered(fill, border, line=1):
    return lambda w, h: [(0, 0, w, h, border), (line, line, w - 2 * line, h - 2 * line, fill)]


def key(fill, border, strip):
    """A key as on a cockpit panel: a frame, and below the legend a strip that
    lights up. The strip keeps clear of the sides."""
    def paint(w, h):
        shapes = [(0, 0, w, h, border), (1, 1, w - 2, h - 2, fill)]
        if strip:
            shapes.append((8, h - 5, w - 16, 3, strip))
        return shapes
    return paint


def svg(width, height, body) -> str:
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">\n'
            f"{body}\n</svg>\n")


def style_files() -> dict:
    files = {}
    # The margins are those of Breeze, so that everything keeps its size.
    panel = frame("", 0, 0, (1, 1, 1, 1), lambda w, h: [(0, 0, w, h, TRACK), (0, 1, w, h - 1, HEAD)], (4, 4, 4, 4))
    # Plasma keeps applets this far from the panel's edges. It reads these
    # margins only when the "thick" frame has a centre.
    panel += '\n<rect id="thick-center" x="0" y="0" width="1" height="1" fill="#000000" fill-opacity="0"/>'
    panel += "\n" + "\n".join(
        f'<rect id="thick-hint-{side}-margin" x="0" y="0" width="8" height="8" fill="#000000" fill-opacity="0"/>'
        for side in ("left", "top", "right", "bottom"))
    files["widgets/panel-background.svg"] = svg(40, 40, panel)

    states = {
        "normal": key(KEY, DIM, None),
        "focus": key(KEY, DIM, CYAN),
        "attention": key(KEY, DIM, AMBER),
        "hover": key(KEY_HOVER, GREY, None),
        "minimized": key(SIDE, TRACK, None),
    }
    # The icon keeps clear of the strip below it.
    tasks = "\n".join(frame(name, 0, 40 * i, (8, 1, 8, 6), paint, (4, 4, 4, 5)) for i, (name, paint) in enumerate(states.items()))
    files["widgets/tasks.svg"] = svg(40, 40 * len(states), tasks)

    files["dialogs/background.svg"] = svg(40, 40, frame("", 0, 0, (6, 6, 6, 6), bordered(HEAD, DIM), (4, 4, 4, 4)))
    files["widgets/tooltip.svg"] = svg(40, 40, frame("", 0, 0, (6, 6, 6, 6), bordered(HEAD, DIM), (4, 4, 4, 4)))
    # Plasma looks for these where windows behind are blurred or not drawn at all.
    for kind in ("translucent", "opaque"):
        for name in ("dialogs/background.svg", "widgets/panel-background.svg", "widgets/tooltip.svg"):
            files[f"{kind}/{name}"] = files[name]
    return files


# --- The window decoration (Aurorae) --------------------------------------

ICONS = {
    "minimize": '<path d="M9 14h10" />',
    "maximize": '<path d="M9.5 6.5h9v9h-9z" />',
    "restore": '<path d="M11.5 6.5h7v7 M9.5 8.5h7v7h-7z" />',
    "close": '<path d="M10 6l8 9 M18 6l-8 9" />',
    # Each button a theme leaves out would be missing from windows, and shown
    # as the window's icon in the settings' preview.
    "alldesktops": '<path d="M10.5 5.5h7 M11.5 5.5v5l-2 2.5h9l-2-2.5v-5 M14 13v4" />',
    "keepabove": '<path d="M9 5.5h10 M14 16.5v-8 M10.5 11.5l3.5-3.5 3.5 3.5" />',
    "keepbelow": '<path d="M9 16.5h10 M14 5.5v8 M10.5 10.5l3.5 3.5 3.5-3.5" />',
    "shade": '<path d="M9 6.5h10 M9 9.5h10" />',
    "appmenu": '<path d="M9.5 6.5h9 M9.5 10.5h9 M9.5 14.5h9" />',
    "help": '<path d="M11 8.5a3 3 0 1 1 4.2 2.7c-.8.4-1.2 1-1.2 1.8v.5 M14 16v.6" />',
}


def button_states(icon: str) -> dict:
    """The fill, border and ink of a button in each state."""
    return {
        "active": (KEY, DIM, WHITE),
        "hover": (KEY_HOVER, AMBER if icon == "close" else GREY, AMBER if icon == "close" else WHITE),
        "pressed": (TRACK, CYAN, WHITE),
        "deactivated": (SIDE, TRACK, DIM),
        "inactive": (SIDE, TRACK, GREY),
        "hover-inactive": (KEY_HOVER, GREY, WHITE),
        "pressed-inactive": (TRACK, CYAN, WHITE),
    }


def button(icon: str) -> str:
    states = button_states(icon)
    parts = []
    for i, (state, (fill, border, ink)) in enumerate(states.items()):
        y = i * 24
        parts.append(
            f'<g id="{state}-center"><rect x="0.5" y="{y + 0.5}" width="27" height="21" fill="{fill}" stroke="{border}"/>'
            f'<g transform="translate(0 {y})" fill="none" stroke="{ink}" stroke-width="1.6" stroke-linecap="square">{ICONS[icon]}</g></g>')
    return svg(28, 24 * len(states), "\n".join(parts))


def decoration_files() -> dict:
    files = {}
    active = frame("decoration", 0, 0, (1, 1, 1, 1), bordered(HEAD, TRACK))
    inactive = frame("decoration-inactive", 0, 20, (1, 1, 1, 1), bordered(SIDE, TRACK))
    files["decoration.svg"] = svg(20, 40, active + "\n" + inactive)
    for name in ICONS:
        files[f"{name}.svg"] = button(name)
    files[f"{DECORATION}rc"] = "\n".join([
        "[General]",
        f"ActiveTextColor={rgb(WHITE)}", f"InactiveTextColor={rgb(GREY)}",
        "UseTextShadow=false", "TitleAlignment=Center", "TitleVerticalAlignment=Center",
        "Animation=0", "Shadow=false", "",
        "[Layout]",
        "BorderLeft=1", "BorderRight=1", "BorderBottom=1",
        "TitleEdgeTop=6", "TitleEdgeBottom=6", "TitleEdgeLeft=8", "TitleEdgeRight=6",
        "TitleEdgeTopMaximized=4", "TitleEdgeBottomMaximized=4", "TitleEdgeLeftMaximized=8", "TitleEdgeRightMaximized=6",
        "TitleBorderLeft=8", "TitleBorderRight=8", "TitleHeight=22",
        "ButtonWidth=28", "ButtonHeight=22", "ButtonSpacing=6", "ButtonMarginTop=0", "ExplicitButtonSpacer=8",
        "PaddingTop=0", "PaddingBottom=0", "PaddingLeft=0", "PaddingRight=0", "",
    ])
    files["metadata.desktop"] = "\n".join([
        "[Desktop Entry]", "Name=ECAM Glareshield",
        "Comment=Slate grey, with framed keys, to go with the ECAM wallpaper",
        "X-KDE-PluginInfo-Author=Kyr4l", f"X-KDE-PluginInfo-Name={DECORATION}",
        f"X-KDE-PluginInfo-Version={VERSION}", "X-KDE-PluginInfo-License=GPLv3", "",
    ])
    return files


# --- GTK apps made with libadwaita ----------------------------------------

GTK_COLORS = """\
/* For GTK apps made with libadwaita. Written by plasma/theme/make.py.
 *
 * Plasma writes the colours of its colour scheme into colors.css, but under
 * names that only the Breeze GTK theme knows. libadwaita ignores GTK themes and
 * has names of its own, so this maps one to the other, for any colour scheme.
 */
:root {
  --accent-bg-color: @theme_selected_bg_color_breeze; --accent-fg-color: @theme_selected_fg_color_breeze;
  --accent-color: @theme_view_active_decoration_color_breeze;
  --destructive-bg-color: mix(@error_color_breeze, @theme_bg_color_breeze, .35); --destructive-fg-color: @theme_fg_color_breeze; --destructive-color: @error_color_breeze;
  --success-bg-color: mix(@success_color_breeze, @theme_bg_color_breeze, .5); --success-fg-color: @theme_fg_color_breeze; --success-color: @success_color_breeze;
  --warning-bg-color: @warning_color_breeze; --warning-fg-color: @theme_base_color_breeze; --warning-color: @warning_color_breeze;
  --error-bg-color: mix(@error_color_breeze, @theme_bg_color_breeze, .35); --error-fg-color: @theme_fg_color_breeze; --error-color: @error_color_breeze;
  --window-bg-color: @theme_bg_color_breeze; --window-fg-color: @theme_fg_color_breeze;
  --view-bg-color: @theme_base_color_breeze; --view-fg-color: @theme_text_color_breeze;
  --headerbar-bg-color: @theme_header_background_breeze; --headerbar-fg-color: @theme_header_foreground_breeze;
  --headerbar-border-color: @borders_breeze; --headerbar-backdrop-color: @theme_header_background_backdrop_breeze;
  --sidebar-bg-color: @theme_header_background_breeze; --sidebar-fg-color: @theme_fg_color_breeze; --sidebar-backdrop-color: @theme_bg_color_breeze; --sidebar-border-color: @borders_breeze;
  --secondary-sidebar-bg-color: @theme_bg_color_breeze; --secondary-sidebar-fg-color: @theme_fg_color_breeze; --secondary-sidebar-backdrop-color: @theme_bg_color_breeze; --secondary-sidebar-border-color: @borders_breeze;
  --card-bg-color: @theme_header_background_breeze; --card-fg-color: @theme_fg_color_breeze; --card-shade-color: @borders_breeze;
  --dialog-bg-color: @theme_bg_color_breeze; --dialog-fg-color: @theme_fg_color_breeze;
  --popover-bg-color: @theme_header_background_breeze; --popover-fg-color: @theme_fg_color_breeze; --popover-shade-color: @borders_breeze;
  --thumbnail-bg-color: @theme_button_background_normal_breeze; --thumbnail-fg-color: @theme_fg_color_breeze;
  --active-toggle-bg-color: @theme_selected_bg_color_breeze; --active-toggle-fg-color: @theme_selected_fg_color_breeze;
}
"""


def gtk_file() -> str:
    """The colours, and the keys of the window borders for the title bars that
    these apps draw themselves. All in one file, so that it is easy to remove."""
    lines = [
        GTK_COLORS,
        "/* The keys of the window borders, as these apps draw their own title bar. */",
        "windowcontrols { border-spacing: 6px; }",
        "windowcontrols > button { min-width: 28px; min-height: 22px; margin: 0; padding: 0; background: none; box-shadow: none; }",
        "/* The app's own symbol is still there, but not seen. */",
        "windowcontrols > button > image { min-width: 28px; min-height: 22px; padding: 0; border-radius: 0; color: transparent; }",
    ]
    for icon in ("minimize", "maximize", "restore", "close"):
        name = "maximize" if icon == "restore" else icon
        window = "window.maximized" if icon == "restore" else "window"
        for state, (fill, border, ink) in button_states(icon).items():
            if state == "deactivated":
                continue
            kind, _, inactive = state.partition("-")
            suffix = {"active": "", "inactive": "", "hover": ":hover", "pressed": ":active"}[kind]
            window_state = ":backdrop" if inactive or kind == "inactive" else ""
            picture = quote(
                '<svg xmlns="http://www.w3.org/2000/svg" width="28" height="22" viewBox="0 0 28 22">'
                f'<g fill="none" stroke="{ink}" stroke-width="1.6" stroke-linecap="square">{ICONS[icon]}</g></svg>')
            lines.append(
                f"{window}{window_state} windowcontrols > button.{name}{suffix} > image {{ "
                f'background: {fill} url("data:image/svg+xml,{picture}") no-repeat center; box-shadow: inset 0 0 0 1px {border}; }}')
    return "\n".join(lines) + "\n"


# --- The global theme -----------------------------------------------------

def global_files() -> dict:
    metadata = f'''{{
    "KPackageStructure": "Plasma/LookAndFeel",
    "KPlugin": {{
        "Authors": [{{ "Name": "Kyr4l" }}],
        "Description": "Slate grey and framed keys that light up, to go with the ECAM wallpaper",
        "Id": "{ID}",
        "License": "GPLv3",
        "Name": "ECAM Glareshield",
        "Version": "{VERSION}"
    }},
    "X-Plasma-APIVersion": "2"
}}
'''
    # No wallpaper and no layout: those stay as they are.
    defaults = "\n".join([
        "[kdeglobals][KDE]", "widgetStyle=Breeze", "",
        "[kdeglobals][General]", f"ColorScheme={SCHEME}", "",
        "[kdeglobals][Icons]", "Theme=breeze-dark", "",
        "[plasmarc][Theme]", f"name={STYLE}", "",
        "[kcminputrc][Mouse]", "cursorTheme=breeze_cursors", "",
        "[kwinrc][org.kde.kdecoration2]", "library=org.kde.kwin.aurorae", f"theme=__aurorae__svg__{DECORATION}", "",
        "[ksplashrc][KSplash]", "Theme=io.github.kyr4l.ecam.splash", "",
    ])
    style_metadata = f'''{{
    "KPackageStructure": "Plasma/Theme",
    "KPlugin": {{
        "Authors": [{{ "Name": "Kyr4l" }}],
        "Description": "Slate grey and framed keys that light up, to go with the ECAM wallpaper",
        "Id": "{STYLE}",
        "License": "GPLv3",
        "Name": "ECAM Glareshield",
        "Version": "{VERSION}"
    }},
    "X-Plasma-API": "5.0"
}}
'''
    return {"metadata": metadata, "defaults": defaults, "style_metadata": style_metadata}


def write(path: Path, text: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def main():
    colors = scheme()
    write(HERE / "colors" / f"{SCHEME}.colors", colors)
    style = HERE / "style"
    g = global_files()
    write(style / "metadata.json", g["style_metadata"])
    write(style / "colors", colors)
    write(style / "plasmarc", "[AdaptiveTransparency]\nenabled=false\n")
    for name, text in style_files().items():
        write(style / name, text)
    for name, text in decoration_files().items():
        write(HERE / "decoration" / name, text)
    write(HERE / "gtk-4.0" / "ecam.css", gtk_file())
    write(HERE / "global" / "metadata.json", g["metadata"])
    write(HERE / "global" / "contents" / "defaults", g["defaults"])


if __name__ == "__main__":
    main()
