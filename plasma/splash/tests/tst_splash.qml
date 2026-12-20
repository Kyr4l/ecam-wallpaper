import QtQuick
import QtTest
import "../../../build/splash/status/contents/splash"

TestCase {
    id: test

    name: "Splash"
    when: windowShown
    width: 1600
    height: 900
    visible: true

    Component {
        id: splash

        Display {}
    }

    /// All the visible text, in the order of the file.
    function texts(item: Item): var {
        if (!item.visible) {
            return [];
        }
        const own = item instanceof Text ? [item] : [];
        return own.concat(...Array.from(item.children).map(texts));
    }

    function read(item: Item): string {
        return texts(item).map(t => t.text.trim()).join("|");
    }

    function make(style: int, stage: int, w: real, h: real): Item {
        const item = createTemporaryObject(splash, test, { style: style, width: w ?? 1600, height: h ?? 900 });
        item.stage = stage;
        return item;
    }

    readonly property string selfTest: "SELF TEST IN PROGRESS|(MAX 40 SECONDS)"

    function test_memo_data() {
        return [
            { tag: "nothing yet", stage: 0, memo: "DISPLAY|.......ON|SESSION|.......ON|DESKTOP|.......ON", current: 0 },
            { tag: "opened", stage: 3, memo: "DISPLAY|ON|SESSION|.......ON|DESKTOP|.......ON", current: 1 },
            { tag: "half a session", stage: 4, memo: "DISPLAY|ON|SESSION|.......ON|DESKTOP|.......ON", current: 1 },
            { tag: "session", stage: 5, memo: "DISPLAY|ON|SESSION|ON|DESKTOP|.......ON", current: 2 },
            { tag: "desktop", stage: 6, memo: "DISPLAY|ON|SESSION|ON|DESKTOP|ON", current: -1 }
        ];
    }

    function test_memo(data) {
        const item = make(Display.Style.Memo, data.stage);
        compare(read(item), selfTest + "|START|" + data.memo);
        compare(item.current, data.current);
    }

    function test_plain_has_nothing_else() {
        const item = make(Display.Style.Plain, 5);
        compare(read(item), selfTest);
        wait(700);
        compare(item.dimmed, false);
    }

    function test_status_data() {
        return [
            { tag: "opened", stage: 3, waiting: "SESSION|.......ON" },
            { tag: "session", stage: 5, waiting: "DESKTOP|.......ON" },
            { tag: "desktop", stage: 6, waiting: "" }
        ];
    }

    function test_status(data) {
        const item = make(Display.Style.Status, data.stage);
        const time = String(item.now.getHours()).padStart(2, "0") + "|H|" + String(item.now.getMinutes()).padStart(2, "0");
        compare(read(item), [selfTest, "CHR", "00:00", "SINCE LOGIN", time].concat(data.waiting ? [data.waiting] : []).join("|"));
    }

    function test_chronometer_runs() {
        const item = make(Display.Style.Status, 5);
        tryVerify(() => read(item).includes("CHR|00:01"), 2500);
        item.stage = 6;
        compare(item.dimmed, false);
    }

    function test_flashes_only_while_waiting() {
        const item = make(Display.Style.Memo, 5);
        tryCompare(item, "dimmed", true);
        compare(texts(item).filter(t => t.opacity < 1).length, 1);
        item.stage = 6;
        compare(item.dimmed, false);
        compare(texts(item).filter(t => t.opacity < 1).length, 0);
    }

    function test_fits_data() {
        const sizes = [["wide", 1600, 900], ["ultrawide", 3440, 1440], ["old", 1024, 768], ["upright", 1080, 1920], ["small", 640, 480]];
        const rows = [];
        for (const [name, w, h] of sizes) {
            for (const [style, s] of [["status", Display.Style.Status], ["memo", Display.Style.Memo]]) {
                rows.push({ tag: name + " " + style, w: w, h: h, style: s });
            }
        }
        return rows;
    }

    function test_fits(data) {
        const item = make(data.style, 4, data.w, data.h);
        waitForRendering(item);
        const boxes = [];
        for (const t of texts(item)) {
            const at = t.mapToItem(item, 0, 0);
            const box = { l: at.x, t: at.y, r: at.x + t.width, b: at.y + t.height, text: t.text };
            verify(box.l >= 0 && box.r <= data.w, t.text + " fits across");
            verify(box.t >= 0 && box.b <= data.h, t.text + " fits down");
            verify(t.font.family === "B612 Mono", "has the font");
            for (const other of boxes) {
                const apart = box.r <= other.l || other.r <= box.l || box.b <= other.t || other.b <= box.t;
                verify(apart, t.text + " is clear of " + other.text);
            }
            boxes.push(box);
        }
    }
}
