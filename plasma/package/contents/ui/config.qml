import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kquickcontrols as KQuickControls
import org.kde.plasma.plasmoid
import "ecam"

ColumnLayout {
    id: root

    // Set by Plasma's dialog.
    property var configDialog
    property var wallpaperConfiguration
    /// The dialog's own form above this page, to line up with.
    readonly property var above: typeof appearanceRoot !== "undefined" ? [appearanceRoot.parentLayout] : []
    property alias formLayout: pageLayout

    /// The wallpaper that is being set up; none in the lock screen's settings.
    readonly property Item wallpaper: typeof Plasmoid !== "undefined" ? Plasmoid.wallpaperGraphicsObject ?? null : null

    property alias cfg_SharedSettings: sharedSettings.checked
    property string cfg_SharedRevision
    property alias cfg_Displays: displays.currentIndex
    property alias cfg_Arrangement: arrangement.currentIndex
    property alias cfg_SwapDisplays: swapDisplays.checked
    property alias cfg_Size: size.value
    property alias cfg_ComponentSize: componentSize.value
    property alias cfg_PositionX: positionX.value
    property alias cfg_PositionY: positionY.value
    property alias cfg_Gap: gap.value
    property alias cfg_BottomMargin: bottomMargin.value
    property alias cfg_MarginTop: marginTop.value
    property alias cfg_MarginLeft: marginLeft.value
    property alias cfg_MarginRight: marginRight.value
    property alias cfg_Engine1: engine1.value
    property alias cfg_Engine2: engine2.value
    property alias cfg_Engine3: engine3.value
    property alias cfg_Engine4: engine4.value
    property alias cfg_Engine5: engine5.value
    property alias cfg_ShowFans: showFans.checked
    property alias cfg_ShowClocks: showClocks.checked
    property alias cfg_ShowProfile: showProfile.checked
    property alias cfg_Resource1: resource1.value
    property alias cfg_Resource2: resource2.value
    property alias cfg_Resource3: resource3.value
    property alias cfg_ShowActions: showActions.checked
    property alias cfg_MemoMessages: memoMessages.checked
    property alias cfg_MemoMail: memoMail.checked
    property alias cfg_MemoOther: memoOther.checked
    property alias cfg_MemoQuiet: memoQuiet.checked
    property alias cfg_MemoPower: memoPower.checked
    property alias cfg_MemoNetwork: memoNetwork.checked
    property alias cfg_MemoVpn: memoVpn.checked
    property alias cfg_MemoBluetooth: memoBluetooth.checked
    property alias cfg_MemoGpu: memoGpu.checked
    property alias cfg_Page: page.currentIndex
    property alias cfg_AlertPages: alertPages.checked
    property alias cfg_CyclePages: cyclePages.value
    property alias cfg_ShowStatusBar: showStatusBar.checked
    property alias cfg_Status1: status1.currentIndex
    property alias cfg_Status2: status2.currentIndex
    property alias cfg_Status3: status3.currentIndex
    property alias cfg_Clock12h: clock12h.checked
    property alias cfg_ClockSeconds: clockSeconds.checked
    property alias cfg_HiddenDisks: hiddenDisks.text
    property alias cfg_Units: units.value
    property alias cfg_LockStyle: lockStyle.value
    property alias cfg_LockSpeed: lockSpeed.value
    property alias cfg_Theme: theme.currentIndex
    property alias cfg_Background: background.currentIndex
    property alias cfg_ColorText: colorText.color
    property alias cfg_ColorLines: colorLines.color
    property alias cfg_ColorNormal: colorNormal.color
    property alias cfg_ColorUnits: colorUnits.color
    property alias cfg_ColorCaution: colorCaution.color
    property alias cfg_ColorWarning: colorWarning.color
    property alias cfg_ColorPanel: colorPanel.color
    property alias cfg_ColorBackground: colorBackground.color
    property alias cfg_BackgroundImage: backgroundImage.text
    property alias cfg_PanelOpacity: panelOpacity.value
    property alias cfg_PanelBorder: panelBorder.checked
    property alias cfg_LineWidth: lineWidth.value
    property alias cfg_Brightness: brightness.value
    property alias cfg_ShiftPixels: shiftPixels.checked
    property alias cfg_NightDim: nightDim.checked
    property alias cfg_NightFrom: nightFrom.value
    property alias cfg_NightTo: nightTo.value
    property alias cfg_NightBrightness: nightBrightness.value
    property alias cfg_AlertCpu: alertCpu.checked
    property alias cfg_CpuMargin: cpuMargin.value
    property alias cfg_AlertGpu: alertGpu.checked
    property alias cfg_GpuHot: gpuHot.value
    property alias cfg_AlertFans: alertFans.checked
    property alias cfg_AlertBattery: alertBattery.checked
    property alias cfg_BatteryLow: batteryLow.value
    property alias cfg_BatteryCritical: batteryCritical.value
    property alias cfg_AlertMemory: alertMemory.checked
    property alias cfg_MemoryHigh: memoryHigh.value
    property alias cfg_StallHigh: stallHigh.value
    property alias cfg_AlertStorage: alertStorage.checked
    property alias cfg_StorageHigh: storageHigh.value
    property alias cfg_NvmeHot: nvmeHot.value
    property alias cfg_AlertNetwork: alertNetwork.checked
    property alias cfg_AlertVpn: alertVpn.checked
    property alias cfg_AlertServices: alertServices.checked
    property alias cfg_IgnoredUnits: ignoredUnits.text
    property alias cfg_QuietCautions: quietCautions.checked
    property alias cfg_Refresh: refresh.value
    property alias cfg_RefreshBattery: refreshBattery.value
    property alias cfg_PauseWhenCovered: pauseWhenCovered.checked
    property alias cfg_GpuReadings: gpuReadings.checked
    property alias cfg_Demo: demo.currentIndex

    /// Plasma lists the default of each setting like another one.
    readonly property var keys: wallpaperConfiguration?.keys().filter(key => !key.endsWith("Default")) ?? []

    /// Whether the page differs from what the screens have in common.
    function differs(shared) {
        return Object.keys(shared).some(key => key !== "SharedRevision" && String(root["cfg_" + key]) !== String(shared[key]));
    }
    function takeShared() {
        const shared = live.sharedSettings();
        for (const key in shared) {
            root["cfg_" + key] = shared[key];
        }
    }
    /// Plasma calls this before it stores the settings. The latest change wins,
    /// and the wallpapers pass it on among themselves.
    function saveConfig() {
        const shared = live.sharedSettings();
        if (cfg_SharedSettings && (Object.keys(shared).length === 0 || differs(shared))) {
            cfg_SharedRevision = String(Date.now());
        }
    }
    Component.onCompleted: {
        // A screen that gets its first ECAM starts with what the others have.
        const fresh = keys.length > 0 && keys.every(
            key => String(wallpaperConfiguration[key]) === String(wallpaperConfiguration[key + "Default"]));
        if (fresh) {
            takeShared();
        }
    }

    /// What the GPUs and disks are called, in the order the settings count them.
    function gpu(i) {
        return live.gpus[i] ?? "(no GPU " + (i + 1) + ")";
    }
    function disk(i) {
        return live.disks[i] ?? "(no disk " + (i + 1) + ")";
    }
    function fan(i) {
        return live.fans[i] ?? "(no fan " + (i + 1) + ")";
    }
    readonly property var gauges: ["Nothing", "CPU", gpu(0), gpu(1), gpu(2), fan(0), fan(1), fan(2), fan(3)]
    readonly property var resources: ["Nothing", "Memory", "Swap", "Battery", disk(0), disk(1), "CPU load", gpu(0) + " load", gpu(1) + " load", "Zram"]

    // Keeps its choice when the names arrive late; a plain ComboBox would go
    // back to the first entry.
    component Choice: QQC2.ComboBox {
        property int value

        currentIndex: value
        onActivated: index => value = index
        onModelChanged: currentIndex = Qt.binding(() => value)
    }

    component Number: QQC2.SpinBox {
        property string unit
        /// Shown instead of 0.
        property string zero

        textFromValue: value => value === 0 && zero ? zero : value + unit
        valueFromText: text => parseInt(text) || 0
    }

    component Slide: RowLayout {
        id: slide

        property int value
        property int from
        property int to
        property string unit

        QQC2.Slider {
            from: slide.from
            to: slide.to
            value: slide.value
            onMoved: slide.value = Math.round(value)
            Layout.preferredWidth: Kirigami.Units.gridUnit * 12
        }
        QQC2.Label {
            text: slide.value + slide.unit
        }
    }

    spacing: Kirigami.Units.largeSpacing

    // The whole screen in small, with the settings as they are on this page.
    Item {
        id: frame

        // The dialog may be on another screen than the one it is about.
        readonly property size screen: root.wallpaper?.width > 0 ? Qt.size(root.wallpaper.width, root.wallpaper.height)
                                                                 : Qt.size(Screen.width, Screen.height)
        readonly property real factor: width / screen.width

        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        // A screen that stands upright would otherwise push everything else away.
        Layout.preferredWidth: Math.min(root.width - Kirigami.Units.gridUnit * 2, Kirigami.Units.gridUnit * 30,
                                        Kirigami.Units.gridUnit * 20 * screen.width / screen.height)
        Layout.preferredHeight: width * screen.height / screen.width
        clip: true

        Item {
            width: frame.screen.width
            height: frame.screen.height
            scale: frame.factor
            transformOrigin: Item.TopLeft

            Backdrop {
                anchors.fill: parent
                picture: backgroundImage.text
                background: background.currentIndex
                custom: colorBackground.color
            }
            EcamDisplay {
                id: live
                anchors.fill: parent
                preview: true
                standsFor: root.wallpaper
                running: visible
                settings: {
                    const values = {};
                    for (const key of root.keys) {
                        values[key] = root["cfg_" + key];
                    }
                    return values;
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: Kirigami.Units.largeSpacing
        Layout.rightMargin: Kirigami.Units.largeSpacing

        QQC2.TabBar {
            id: tabs
            Layout.fillWidth: true

            Repeater {
                model: ["Layout", "Gauges", "Pages", "Look", "Alerts", "Behaviour"].concat(root.wallpaper ? [] : ["Lock screen"])
                delegate: QQC2.TabButton {
                    required property string modelData
                    text: modelData
                }
            }
        }
        QQC2.Button {
            icon.name: "edit-undo"
            text: "Defaults"
            onClicked: {
                for (const key of root.keys) {
                    if (key === "SharedRevision") {
                        continue;
                    }
                    const normal = root.wallpaperConfiguration[key + "Default"];
                    if (normal !== undefined && root["cfg_" + key] !== undefined) {
                        root["cfg_" + key] = normal;
                    }
                }
            }
        }
    }

    FileDialog {
        id: pictureDialog
        nameFilters: ["Pictures (*.png *.jpg *.jpeg *.webp *.avif *.jxl)"]
        onAccepted: backgroundImage.text = selectedFile
    }

    StackLayout {
        currentIndex: tabs.currentIndex
        Layout.fillWidth: true

        Kirigami.FormLayout {
            id: pageLayout
            twinFormLayouts: root.above

            QQC2.CheckBox {
                id: sharedSettings
                Kirigami.FormData.label: "Several screens:"
                text: "Same settings on all screens"
                // The others may have changed while this screen went its own way.
                onToggled: if (checked) root.takeShared()
            }
            QQC2.Label {
                text: "This tab and the page stay each screen's own."
                font: Kirigami.Theme.smallFont
                opacity: 0.7
            }
            QQC2.ComboBox {
                id: displays
                Kirigami.FormData.label: "Show:"
                model: ["Both displays", "Gauges and messages", "System pages", "Automatic: spread over the screens"]
            }
            QQC2.Label {
                visible: displays.currentIndex === 3
                text: "Alone, a screen shows both. Otherwise the main screen shows the gauges, and the others a system page each, from left to right."
                font: Kirigami.Theme.smallFont
                opacity: 0.7
                wrapMode: Text.Wrap
                Layout.maximumWidth: Kirigami.Units.gridUnit * 20
            }
            QQC2.ComboBox {
                id: arrangement
                Kirigami.FormData.label: "Arrangement:"
                model: ["Automatic", "Side by side", "Stacked"]
            }
            QQC2.CheckBox {
                id: swapDisplays
                text: "System pages first"
            }
            Slide {
                id: size
                Kirigami.FormData.label: "Size of the displays:"
                from: 10
                to: 100
                unit: " %"
            }
            Slide {
                id: componentSize
                Kirigami.FormData.label: "Size of their components:"
                from: 50
                to: 200
                unit: " %"
            }
            Slide {
                id: positionX
                Kirigami.FormData.label: "Horizontal position:"
                from: 0
                to: 100
                unit: " %"
            }
            Slide {
                id: positionY
                Kirigami.FormData.label: "Vertical position:"
                from: 0
                to: 100
                unit: " %"
            }
            Slide {
                id: gap
                Kirigami.FormData.label: "Space between displays:"
                from: 0
                to: 200
                unit: " px"
            }
            Item {
                Kirigami.FormData.label: "Distance to the edges of the screen"
                Kirigami.FormData.isSection: true
            }
            Number {
                id: bottomMargin
                Kirigami.FormData.label: "Bottom:"
                from: 0
                to: 1000
                unit: " px"
            }
            Number {
                id: marginTop
                Kirigami.FormData.label: "Top:"
                from: 0
                to: 1000
                unit: " px"
            }
            Number {
                id: marginLeft
                Kirigami.FormData.label: "Left:"
                from: 0
                to: 1000
                unit: " px"
            }
            Number {
                id: marginRight
                Kirigami.FormData.label: "Right:"
                from: 0
                to: 1000
                unit: " px"
            }
        }
        Kirigami.FormLayout {
            id: pageEngines
            twinFormLayouts: root.above

            Choice {
                id: engine1
                Kirigami.FormData.label: "Gauge 1:"
                model: root.gauges
            }
            Choice {
                id: engine2
                Kirigami.FormData.label: "Gauge 2:"
                model: root.gauges
            }
            Choice {
                id: engine3
                Kirigami.FormData.label: "Gauge 3:"
                model: root.gauges
            }
            Choice {
                id: engine4
                Kirigami.FormData.label: "Gauge 4:"
                model: root.gauges
            }
            Choice {
                id: engine5
                Kirigami.FormData.label: "Gauge 5:"
                model: root.gauges
            }
            QQC2.CheckBox {
                id: showFans
                text: "Fan speeds"
            }
            QQC2.CheckBox {
                id: showClocks
                text: "Clock speeds"
            }
            QQC2.CheckBox {
                id: showProfile
                text: "Power profile and draw"
            }
            Item {
                Kirigami.FormData.label: "Resources"
                Kirigami.FormData.isSection: true
            }
            Choice {
                id: resource1
                Kirigami.FormData.label: "Bar 1:"
                model: root.resources
            }
            Choice {
                id: resource2
                Kirigami.FormData.label: "Bar 2:"
                model: root.resources
            }
            Choice {
                id: resource3
                Kirigami.FormData.label: "Bar 3:"
                model: root.resources
            }
            Item {
                Kirigami.FormData.label: "Messages and memos"
                Kirigami.FormData.isSection: true
            }
            QQC2.CheckBox {
                id: showActions
                text: "Blue lines with what to do"
            }
            QQC2.CheckBox {
                id: memoMessages
                text: "Unread messages"
            }
            QQC2.CheckBox {
                id: memoMail
                text: "Unread mail"
            }
            QQC2.CheckBox {
                id: memoOther
                text: "Other notifications"
            }
            QQC2.CheckBox {
                id: memoQuiet
                text: "Do Not Disturb"
            }
            QQC2.CheckBox {
                id: memoPower
                text: "Power supply"
            }
            QQC2.CheckBox {
                id: memoNetwork
                text: "Network"
            }
            QQC2.CheckBox {
                id: memoVpn
                text: "VPN"
            }
            QQC2.CheckBox {
                id: memoBluetooth
                text: "Bluetooth"
            }
            QQC2.CheckBox {
                id: memoGpu
                text: "Discrete GPU"
            }
        }
        Kirigami.FormLayout {
            id: pagePages
            twinFormLayouts: root.above

            QQC2.ComboBox {
                id: page
                Kirigami.FormData.label: "Page:"
                model: ["Overview", "System", "Electrical", "CPU", "Storage"]
            }
            QQC2.Label {
                text: "Also in the desktop's right-click menu"
                opacity: 0.7
            }
            QQC2.CheckBox {
                id: alertPages
                text: "Alerts call up their page"
            }
            Number {
                id: cyclePages
                Kirigami.FormData.label: "Next page after:"
                from: 0
                to: 3600
                unit: " s"
                zero: "Never"
            }
            Item {
                Kirigami.FormData.label: "Bottom line"
                Kirigami.FormData.isSection: true
            }
            QQC2.CheckBox {
                id: showStatusBar
                text: "Show"
            }
            QQC2.ComboBox {
                id: status1
                Kirigami.FormData.label: "Left:"
                model: ["Nothing", "NVMe temperature", "CPU temperature", "Chipset temperature", "Clock", "Date", "Uptime", "Battery", "GPU temperature"]
                enabled: showStatusBar.checked
            }
            QQC2.ComboBox {
                id: status2
                Kirigami.FormData.label: "Middle:"
                model: ["Nothing", "NVMe temperature", "CPU temperature", "Chipset temperature", "Clock", "Date", "Uptime", "Battery", "GPU temperature"]
                enabled: showStatusBar.checked
            }
            QQC2.ComboBox {
                id: status3
                Kirigami.FormData.label: "Right:"
                model: ["Nothing", "NVMe temperature", "CPU temperature", "Chipset temperature", "Clock", "Date", "Uptime", "Battery", "GPU temperature"]
                enabled: showStatusBar.checked
            }
            QQC2.CheckBox {
                id: clock12h
                text: "12-hour clock"
            }
            QQC2.CheckBox {
                id: clockSeconds
                text: "Show seconds in clock"
            }
            Item {
                Kirigami.FormData.label: "Disks"
                Kirigami.FormData.isSection: true
            }
            QQC2.TextField {
                id: hiddenDisks
                Kirigami.FormData.label: "Hide:"
                placeholderText: "Names as shown, e.g. ROOT, DATA"
            }
        }
        Kirigami.FormLayout {
            id: pageLook
            twinFormLayouts: root.above

            QQC2.ComboBox {
                id: theme
                Kirigami.FormData.label: "Colours:"
                model: ["ECAM", "CRT", "Ice", "Night", "Custom"]
            }
            KQuickControls.ColorButton {
                id: colorText
                Kirigami.FormData.label: "Text:"
                enabled: theme.currentIndex === 4
            }
            KQuickControls.ColorButton {
                id: colorLines
                Kirigami.FormData.label: "Lines:"
                enabled: theme.currentIndex === 4
            }
            KQuickControls.ColorButton {
                id: colorNormal
                Kirigami.FormData.label: "Normal values:"
                enabled: theme.currentIndex === 4
            }
            KQuickControls.ColorButton {
                id: colorUnits
                Kirigami.FormData.label: "Units and actions:"
                enabled: theme.currentIndex === 4
            }
            KQuickControls.ColorButton {
                id: colorCaution
                Kirigami.FormData.label: "Cautions:"
                enabled: theme.currentIndex === 4
            }
            KQuickControls.ColorButton {
                id: colorWarning
                Kirigami.FormData.label: "Warnings:"
                enabled: theme.currentIndex === 4
            }
            QQC2.ComboBox {
                id: background
                Kirigami.FormData.label: "Background:"
                model: ["Black", "ECAM grey", "Custom"]
            }
            KQuickControls.ColorButton {
                id: colorPanel
                Kirigami.FormData.label: "Displays:"
                enabled: background.currentIndex === 2
            }
            KQuickControls.ColorButton {
                id: colorBackground
                Kirigami.FormData.label: "Around them:"
                enabled: background.currentIndex === 2
            }
            RowLayout {
                Kirigami.FormData.label: "Picture behind:"

                QQC2.TextField {
                    id: backgroundImage
                    placeholderText: "None"
                }
                QQC2.Button {
                    icon.name: "document-open"
                    text: "Choose a picture"
                    display: QQC2.AbstractButton.IconOnly
                    onClicked: pictureDialog.open()
                }
            }
            Slide {
                id: panelOpacity
                Kirigami.FormData.label: "Display opacity:"
                from: 0
                to: 100
                unit: " %"
            }
            QQC2.CheckBox {
                id: panelBorder
                text: "Border around displays"
            }
            Slide {
                id: lineWidth
                Kirigami.FormData.label: "Line thickness:"
                from: 50
                to: 250
                unit: " %"
            }
            Slide {
                id: brightness
                Kirigami.FormData.label: "Brightness:"
                from: 20
                to: 100
                unit: " %"
            }
            QQC2.CheckBox {
                id: shiftPixels
                text: "Shift slowly against burn-in"
            }
            Item {
                Kirigami.FormData.label: "Night"
                Kirigami.FormData.isSection: true
            }
            QQC2.CheckBox {
                id: nightDim
                text: "Dim at night"
            }
            Number {
                id: nightFrom
                Kirigami.FormData.label: "From:"
                from: 0
                to: 23
                unit: " h"
                enabled: nightDim.checked
            }
            Number {
                id: nightTo
                Kirigami.FormData.label: "To:"
                from: 0
                to: 23
                unit: " h"
                enabled: nightDim.checked
            }
            Slide {
                id: nightBrightness
                Kirigami.FormData.label: "Brightness at night:"
                from: 10
                to: 100
                unit: " %"
                enabled: nightDim.checked
            }
        }
        Kirigami.FormLayout {
            id: pageAlerts
            twinFormLayouts: root.above

            QQC2.CheckBox {
                id: alertCpu
                text: "CPU overheat"
            }
            Number {
                id: cpuMargin
                Kirigami.FormData.label: "Degrees below its limit:"
                from: 0
                to: 40
                unit: " °C"
                enabled: alertCpu.checked
            }
            QQC2.CheckBox {
                id: alertGpu
                text: "GPU overheat"
            }
            Number {
                id: gpuHot
                Kirigami.FormData.label: "At:"
                from: 50
                to: 110
                unit: " °C"
                enabled: alertGpu.checked
            }
            QQC2.CheckBox {
                id: alertFans
                text: "Fan stopped while hot"
            }
            QQC2.CheckBox {
                id: alertBattery
                text: "Battery"
            }
            Number {
                id: batteryLow
                Kirigami.FormData.label: "Low at:"
                from: 5
                to: 80
                unit: " %"
                enabled: alertBattery.checked
            }
            Number {
                id: batteryCritical
                Kirigami.FormData.label: "Emergency at:"
                from: 1
                to: 50
                unit: " %"
                enabled: alertBattery.checked
            }
            QQC2.CheckBox {
                id: alertMemory
                text: "Memory"
            }
            Number {
                id: memoryHigh
                Kirigami.FormData.label: "Used above:"
                from: 50
                to: 95
                unit: " %"
                enabled: alertMemory.checked
            }
            Number {
                id: stallHigh
                Kirigami.FormData.label: "Programs waiting for it above:"
                from: 1
                to: 100
                unit: " %"
                enabled: alertMemory.checked
            }
            QQC2.CheckBox {
                id: alertStorage
                text: "Storage"
            }
            Number {
                id: storageHigh
                Kirigami.FormData.label: "Disk filled above:"
                from: 50
                to: 97
                unit: " %"
                enabled: alertStorage.checked
            }
            Number {
                id: nvmeHot
                Kirigami.FormData.label: "NVMe hotter than:"
                from: 40
                to: 100
                unit: " °C"
                enabled: alertStorage.checked
            }
            QQC2.CheckBox {
                id: alertNetwork
                text: "No network"
            }
            QQC2.CheckBox {
                id: alertVpn
                text: "VPN dropped (for 10 minutes)"
            }
            QQC2.CheckBox {
                id: alertServices
                text: "Failed system services"
            }
            QQC2.TextField {
                id: ignoredUnits
                Kirigami.FormData.label: "Ignore services:"
                placeholderText: "e.g. cups, snap*"
            }
            QQC2.CheckBox {
                id: quietCautions
                text: "Hold cautions in Do Not Disturb; warnings always show"
            }
        }
        Kirigami.FormLayout {
            id: pageBehaviour
            twinFormLayouts: root.above

            Number {
                id: refresh
                Kirigami.FormData.label: "Refresh every:"
                from: 1
                to: 60
                unit: " s"
            }
            Number {
                id: refreshBattery
                Kirigami.FormData.label: "On battery:"
                from: 0
                to: 60
                unit: " s"
                zero: "The same"
            }
            QQC2.CheckBox {
                id: pauseWhenCovered
                text: "Stop while a maximised window covers the screen"
            }
            QQC2.CheckBox {
                id: gpuReadings
                text: "Read NVIDIA load and temperature (uses about 22 MB more memory)"
            }
            Choice {
                id: units
                Kirigami.FormData.label: "Units:"
                model: ["As in Plasma (" + (["IEC", "JEDEC", "Metric"][live.plasmaUnits - 1] ?? "IEC") + ")",
                    "IEC: 1 GiB = 1024 MiB", "JEDEC: 1 GB = 1024 MB", "Metric: 1 GB = 1000 MB"]
            }
            QQC2.ComboBox {
                id: demo
                Kirigami.FormData.label: "Show:"
                model: ["This computer", "Demo: normal", "Demo: caution", "Demo: warning"]
            }
        }
        // Only in the settings of the lock screen.
        Kirigami.FormLayout {
            id: pageLock
            twinFormLayouts: root.above

            Choice {
                id: lockStyle
                Kirigami.FormData.label: "Opening:"
                model: ["Glide: the clock moves up to the login", "Clock only: the gauges come with the login", "Page change: a hard cut with a self test"]
            }
            Number {
                id: lockSpeed
                Kirigami.FormData.label: "Movement:"
                enabled: lockStyle.value !== 2
                from: 150
                to: 1500
                stepSize: 50
                unit: " ms"
            }
            QQC2.Label {
                text: "These need ECAM's lock screen to be installed, see the README."
                font: Kirigami.Theme.smallFont
            }
        }
    }
}
