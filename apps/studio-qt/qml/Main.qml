import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

// ZAC Studio Q1 — full native tuning workstation over the shared Q1 Rust
// service (`zac_q1_command_json` via Backend). Graphite, original design.
//
// All DSP values, ranges, responses and analysis results come from Rust
// state documents (`backend.q1StateJson`); QML performs no filter math
// and duplicates no business logic. Edits are draft-only: there is no
// physical apply path — the APPLY affordance asks Rust to refuse with
// E_H2_NOT_REQUESTED and shows that refusal. Unknown/unverified fields
// are shown disabled with reasons, never as writable controls.
ApplicationWindow {
    id: root
    visible: true
    width: 1280
    height: 720
    minimumWidth: 1024
    minimumHeight: 600
    title: "ZAC Studio — Q1 tuning workstation (draft-only, H2 NOT_REQUESTED)"
    color: "#171a1f"
    objectName: "mainWindow"

    palette.window: "#171a1f"
    palette.windowText: "#d7dce4"
    palette.base: "#1e2229"
    palette.alternateBase: "#232830"
    palette.text: "#d7dce4"
    palette.button: "#262c35"
    palette.buttonText: "#d7dce4"
    palette.highlight: "#2f6f9e"
    palette.highlightedText: "#ffffff"
    palette.toolTipBase: "#11151b"
    palette.toolTipText: "#e8edf3"

    // ---- presentation state (display only; authority lives in Rust) -------
    property var q1: {
        try { return backend.q1StateJson ? JSON.parse(backend.q1StateJson) : null; }
        catch (e) { return null; }
    }
    property var snapshotDoc: {
        try { return backend.snapshotJson ? JSON.parse(backend.snapshotJson) : null; }
        catch (e) { return null; }
    }
    property var channels: (q1 && q1.channels) ? q1.channels : []
    property var draftChannels: (q1 && q1.draft && q1.draft.present && q1.draft.channels) ? q1.draft.channels : []
    property var caps: {
        try { return backend.capabilitiesJson ? JSON.parse(backend.capabilitiesJson) : {}; }
        catch (e) { return {}; }
    }
    property bool hasState: q1 !== null
    property bool hasDraft: backend.draftPresent
    property int currentTab: 0
    property string sourceLabel: backend.simulated ? "SIMULATOR" : (backend.connected ? "REAL USB HID" : "DISCONNECTED")
    // Trace visibility toggles (display choices only).
    property bool showPeq: true
    property bool showHpf: true
    property bool showLpf: true
    property bool showCombined: true
    property bool showSnapshot: true
    property bool showDraft: true
    property double freqZoom: 1.0 // 1 = full 20 Hz..20 kHz audio band
    property var cursorPoint: null // {freq, db} | null
    property int graphBand: -1 // PEQ band selected in graph/table sync
    property real graphHeightPx: 0
    // Last Q1 command results kept for the workspaces that render them.
    property var lastReply: null // {command, ok, errorCode, errorMessage, responseJson}
    property var h1ExportDoc: null
    property var presetList: []
    property string presetListError: ""
    property var presetCompareDoc: null
    property string presetExportPending: ""
    property string presetExportJsonText: ""
    property var measurementList: []
    property string measurementListError: ""
    property var measurementPreview: null
    property var autoEqProposal: null
    property var autoTaResult: null
    property string lastPresetAction: ""
    // TA distance inputs (metres for display; sent in the chosen unit).
    property var taDistances: ({})
    property string taUnit: "cm"
    property string taReference: ""
    property double taTemperature: 20.0
    property bool taProvisionalOptIn: false
    property int selectedPresetIndex: -1
    property string selectedMeasurementId: ""
    // Smoke-scenario driver (screenshot harness only, from main.cpp context
    // properties; empty in normal launches and in QML-only tests).
    property string smokeScenario: (typeof smokeScenarioCtx !== "undefined" && smokeScenarioCtx) ? smokeScenarioCtx : ""
    property int smokeChannel: (typeof smokeChannelCtx !== "undefined" && smokeChannelCtx !== "") ? parseInt(smokeChannelCtx) : -1
    property int smokeStep: 0
    property int smokeReqId: 0
    // Q1-07 Medium-4: deferred disconnect/switch action awaiting the
    // discard-confirm dialog ("" = none, "disconnect", "real"/"simulator").
    property string pendingDiscardAction: ""
    function guardedDisconnect() {
        if (backend.dirtyCount > 0) {
            root.pendingDiscardAction = "disconnect";
            discardDialog.open();
        } else {
            backend.requestDisconnect();
        }
    }
    function guardedModeSwitch(mode) {
        if (backend.dirtyCount > 0 && backend.connected) {
            root.pendingDiscardAction = mode;
            discardDialog.open();
        } else {
            backend.selectedMode = mode;
        }
    }
    property bool smokeDone: false

    readonly property var channelColors: ["#7fd4ff", "#9be15d", "#ffd97a", "#ff9e7a",
                                          "#c792ea", "#6ee7c8", "#ffb3d9", "#a5d6a7",
                                          "#f48fb1", "#fff176"]
    readonly property var channelNames: ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10"]

    function chLabel(i) { return root.channelNames[i] || ("H" + (i + 1)); }
    function lv(w) { return w; } // layout width is root.width; kept for readability
    function selData() {
        var i = backend.selectedChannel;
        if (i < 0) return null;
        var src = (root.draftChannels.length === 10 && root.hasDraft) ? root.draftChannels[i] : root.channels[i];
        return src || null;
    }
    function snapData(i) { return root.channels[i] || null; }
    function isDecoded(ch) { return ch && ch.data_status === "decoded"; }
    function fmtDb(v) { return (v === null || v === undefined) ? "unknown" : (Math.round(v * 10) / 10) + " dB"; }
    function fmtHz(v) {
        if (v === null || v === undefined) return "unknown";
        return v >= 1000 ? (Math.round(v / 10) / 100) + " kHz" : Math.round(v) + " Hz";
    }
    function fmtNum(v, digits) {
        if (v === null || v === undefined) return "unknown";
        return Number(v).toFixed(digits);
    }
    function chGain(i) {
        var ch = root.channels[i];
        return (ch && ch.gain_db !== null && ch.gain_db !== undefined) ? fmtDb(ch.gain_db) : "—";
    }
    function chState(i) {
        var ch = root.channels[i];
        if (!ch || ch.enabled === null || ch.enabled === undefined) return "?";
        return ch.enabled ? "on" : "mute";
    }
    function perChannelDirty(i) {
        if (!root.q1 || !root.q1.draft || !root.q1.draft.per_channel_changed_fields) return false;
        var arr = root.q1.draft.per_channel_changed_fields;
        for (var k = 0; k < arr.length; k++)
            if (arr[k].channel === root.chLabel(i)) return !!arr[k].dirty;
        return false;
    }
    function q1Cmd(command, args) {
        var req = { command: command, args: args || {} };
        return backend.q1Command(JSON.stringify(req), backend.q1Generation);
    }
    function refreshState() { backend.requestQ1State(backend.q1Generation); }
    function ensureSnapshot() {
        // Q1 draft exists only after a Rust `take_snapshot`; call it once
        // after every successful connect (Q0 snapshot alone has no draft).
        if (backend.connected)
            q1Cmd("take_snapshot", {});
    }
    // --- screenshot-smoke scenario driver (ZAC_QT_SMOKE_SCENARIO) ----------
    // Runs real Rust commands in sequence (one outstanding at a time) so
    // captures show populated DEMO workflows, never empty pages. Inert in
    // normal launches (smokeScenario === "").
    function smokeIssue(command, args) { root.smokeReqId = root.q1Cmd(command, args); }
    function advanceSmoke() {
        if (root.smokeDone) { smokeTimer.stop(); return; }
        if (!backend.connected || !root.hasDraft) return;
        if (root.smokeChannel >= 0 && backend.selectedChannel !== root.smokeChannel)
            backend.selectChannel(root.smokeChannel);
        if (root.smokeScenario === "") { root.smokeDone = true; smokeTimer.stop(); return; }
        if (root.smokeReqId !== 0 && backend.lastCompletedRequestId < root.smokeReqId) return;
        if (root.smokeScenario === "tuning-h6") { root.smokeDone = true; smokeTimer.stop(); return; }
        if (root.smokeScenario === "ta") {
            if (root.smokeStep === 0) {
                root.smokeStep = 1;
                root.taDistances = { H1: 85, H2: 110, H3: 140, H4: 115, H5: 190,
                                     H6: 200, H7: 230, H8: 240, H9: 260, H10: 120 };
                var rows = [];
                for (var i = 0; i < 10; i++)
                    rows.push({ channel: root.chLabel(i), distance: root.taDistances[root.chLabel(i)] });
                root.smokeIssue("auto_ta_manual", { channels: rows, distance_unit: "cm", temperature_c: 20 });
            } else { root.smokeDone = true; smokeTimer.stop(); }
            return;
        }
        if (root.smokeScenario === "presets") {
            if (root.smokeStep === 0) {
                root.smokeStep = 1;
                root.smokeIssue("preset_save", { name: "DEMO snapshot preset", overwrite: true });
            } else if (root.smokeStep === 1) {
                root.smokeStep = 2;
                root.smokeIssue("preset_save", { name: "DEMO draft preset", include_draft: true, overwrite: true });
            } else if (root.smokeStep === 2) {
                root.smokeStep = 3;
                root.smokeIssue("preset_list", {});
            } else {
                if (root.presetList.length > 0) root.selectedPresetIndex = 0;
                root.smokeDone = true; smokeTimer.stop();
            }
            return;
        }
        if (root.smokeScenario === "measurement") {
            if (root.smokeStep === 0) {
                root.smokeStep = 1;
                root.smokeIssue("measurement_demo", {});
            } else if (root.smokeStep === 1) {
                root.smokeStep = 2;
                root.smokeIssue("measurement_list", {});
            } else if (root.smokeStep === 2) {
                root.smokeStep = 3;
                var mid = root.measurementList.length > 0 ? (root.measurementList[0].measurement_id || "") : "";
                if (mid !== "") {
                    root.selectedMeasurementId = mid;
                    root.smokeIssue("measurement_preview", { measurement_id: mid, max_points: 256 });
                } else { root.smokeDone = true; smokeTimer.stop(); }
            } else if (root.smokeStep === 3) {
                root.smokeStep = 4;
                root.smokeIssue("auto_eq_propose", {
                    channel: "H1", demo: true, target_db: 0.0, freq_min_hz: 20, freq_max_hz: 20000,
                    max_boost_db: 6.0, max_cut_db: 12.0, cuts_only: false });
            } else { root.smokeDone = true; smokeTimer.stop(); }
            return;
        }
        root.smokeDone = true; smokeTimer.stop();
    }

    Component.onCompleted: {
        if (typeof smokeView !== "undefined" && smokeView !== "") {
            var views = { "tuning": 0, "routing": 1, "ta": 2, "presets": 3,
                          "measurement": 4, "autoeq": 4, "autota": 4, "diagnostics": 5 };
            if (views[smokeView] !== undefined)
                root.currentTab = views[smokeView];
        }
    }

    Connections {
        target: backend
        function onConnectedChanged() {
            if (backend.connected) {
                // Give the Rust session a moment, then take the coherent
                // Q1 snapshot (creates the draft) before any editing.
                root.ensureSnapshot();
            }
        }
        function onQ1CommandFinished(requestId, command, ok, errorCode, errorMessage, responseJson) {
            var resp = null;
            try { resp = responseJson ? JSON.parse(responseJson) : null; } catch (e) { resp = null; }
            root.lastReply = { command: command, ok: ok, code: errorCode,
                               message: errorMessage, json: resp, raw: responseJson };
            if (command === "export_h1" && resp)
                root.h1ExportDoc = resp;
            if (command === "preset_list" && resp) {
                root.presetList = ok ? (resp.presets || resp.items || []) : [];
                root.presetListError = ok ? "" : (errorCode + ": " + errorMessage);
                if (ok && root.presetList.length > 0
                    && (root.selectedPresetIndex < 0 || root.selectedPresetIndex >= root.presetList.length))
                    root.selectedPresetIndex = 0;
            }
            if (command === "measurement_list" && resp) {
                root.measurementList = ok ? (resp.measurements || []) : [];
                root.measurementListError = ok ? "" : (errorCode + ": " + errorMessage);
            }
            if (command === "measurement_preview" && resp) {
                root.measurementPreview = resp;
                if (resp.measurement_id) root.selectedMeasurementId = resp.measurement_id;
            }
            if (command === "preset_compare") {
                // Q1-12: keep the diff visible (was never assigned before,
                // so compare results were invisible even on success).
                root.presetCompareDoc = resp;
            }
            if (command === "auto_eq_propose" && resp)
                root.autoEqProposal = resp;
            if (command === "auto_ta_manual" || command === "auto_ta_acoustic") {
                if (resp)
                    root.autoTaResult = resp;
            }
            if (command.indexOf("preset_") === 0)
                root.lastPresetAction = command + (ok ? " succeeded." : " failed: " + errorCode + " — " + errorMessage);
            // Keep lists coherent after mutations (issued only now that the
            // mutating request has completed — never supersede it).
            if (ok && (command === "preset_save" || command === "preset_delete"
                       || command === "preset_rename" || command === "preset_import"))
                root.q1Cmd("preset_list", {});
            if (ok && (command === "measurement_demo" || command === "measurement_delete"
                       || command === "measurement_import_csv" || command === "measurement_import_wav"))
                root.q1Cmd("measurement_list", {});
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // ---- top connection bar -------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 52
            color: "#1c2027"
            objectName: "toolbar"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 16
                spacing: 7
                Label {
                    text: "ZAC Studio"
                    font.pixelSize: root.width >= 1500 ? 17 : 15
                    font.bold: true
                    color: "#e8edf3"
                    Accessible.name: "ZAC Studio"
                }
                Label {
                    text: "Q1"
                    visible: root.width >= 1500
                    font.pixelSize: 12
                    font.bold: true
                    color: "#7fb2d9"
                }
                Rectangle { visible: root.width >= 1500; Layout.preferredWidth: 1; Layout.preferredHeight: 26; color: "#343b46"; Layout.alignment: Qt.AlignVCenter }

                Label { text: "Source:"; visible: root.width >= 1500; color: "#9aa4b2"; font.pixelSize: 12 }
                ComboBox {
                    id: modeCombo
                    objectName: "modeCombo"
                    Accessible.name: "Connection source (explicit, never automatic)"
                    Layout.preferredWidth: root.width >= 1500 ? 196 : 200
                    model: ["Simulator (fixtures)", "Real USB HID"]
                    currentIndex: backend.selectedMode === "real" ? 1 : 0
                    contentItem: Text {
                        leftPadding: 8; rightPadding: 24
                        text: modeCombo.displayText
                        font.pixelSize: 12
                        color: "#d7dce4"
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                    ToolTip.visible: hovered
                    ToolTip.text: "Explicit source selection. Switching disconnects and clears all data; there is never an automatic fallback."
                    onCurrentIndexChanged: {
                        root.guardedModeSwitch((currentIndex === 1) ? "real" : "simulator");
                    }
                }
                Button {
                    id: connectBtn
                    objectName: "connectButton"
                    Accessible.name: backend.connected ? "Disconnect" : "Connect to selected source"
                    text: backend.connected ? "Disconnect" : "Connect"
                    enabled: !backend.busy
                    Layout.preferredWidth: root.width >= 1500 ? 92 : 84
                    onClicked: backend.connected ? root.guardedDisconnect() : backend.requestConnect()
                }
                Button {
                    text: "Refresh"
                    objectName: "refreshButton"
                    Accessible.name: "Refresh snapshot and Q1 state"
                    enabled: !backend.busy
                    Layout.preferredWidth: root.width >= 1500 ? 84 : 72
                    ToolTip.visible: hovered
                    ToolTip.text: "Re-read the connected source and refresh the coherent Q1 state."
                    onClicked: { backend.requestSnapshot(); root.refreshState(); }
                }
                Button {
                    text: "List USB"
                    objectName: "listDevicesButton"
                    Accessible.name: "Enumerate USB HID devices (read-only)"
                    enabled: !backend.busy && backend.selectedMode === "real"
                    Layout.preferredWidth: root.width >= 1500 ? 84 : 72
                    onClicked: backend.requestListDevices()
                }
                Item { Layout.fillWidth: true }

                Rectangle {
                    color: "#232830"; border.color: "#3a4049"; radius: 3
                    implicitWidth: srcLabel.implicitWidth + 14
                    implicitHeight: 24
                    ToolTip.visible: false
                    Label {
                        id: srcLabel
                        anchors.centerIn: parent
                        objectName: "sourceStateLabel"
                        text: (backend.demoSourceLabel !== "" && root.width >= 1300 ? backend.demoSourceLabel + " · " : "")
                              + "Source: " + root.sourceLabel
                        color: backend.simulated ? "#ffd97a" : (backend.connected ? "#8fd694" : "#aeb7c4")
                        font.pixelSize: 12; font.bold: true
                    }
                }
                Label {
                    objectName: "firmwareLabel"
                    text: "FW " + (backend.firmware !== "" ? backend.firmware : "unknown")
                    color: "#c3ccd8"; font.pixelSize: root.width >= 1500 ? 12 : 11; font.bold: true
                    Layout.minimumWidth: 118
                }
                Label {
                    objectName: "generationLabel"
                    visible: root.width >= 1500
                    text: "gen " + (root.hasState ? backend.q1Generation : backend.snapshotGeneration)
                    color: "#9aa4b2"; font.pixelSize: 11
                    ToolTip.text: "Bridge snapshot generation. Late replies for older generations are discarded."
                }
                Label {
                    objectName: "dirtyLabel"
                    visible: root.hasDraft
                    text: backend.dirtyCount > 0 ? "● draft dirty"
                                                 : (root.width >= 1500 ? "draft clean" : "clean")
                    color: backend.dirtyCount > 0 ? "#ffd97a" : "#8b95a5"
                    font.pixelSize: 11; font.bold: backend.dirtyCount > 0
                }
                Rectangle {
                    objectName: "applyBlockedBadge"
                    ToolTip.visible: false
                    color: "#3a1414"; border.color: "#a94442"; radius: 3
                    implicitWidth: applyBadgeLabel.implicitWidth + 14
                    implicitHeight: 24
                    Label {
                        id: applyBadgeLabel
                        anchors.centerIn: parent
                        text: root.width >= 1500 ? "APPLY blocked — H2 (hardware write policy)"
                                                 : "APPLY blocked — H2 policy"
                        color: "#f2b8b5"; font.pixelSize: 11; font.bold: true
                    }
                }
                Label {
                    objectName: "timestampLabel"
                    text: backend.lastUpdated !== "" ? backend.lastUpdated : "--:--:--"
                    color: "#aeb7c4"; font.pixelSize: 11
                    Layout.minimumWidth: 80
                    Layout.preferredWidth: 80
                    Layout.alignment: Qt.AlignRight
                    horizontalAlignment: Text.AlignRight
                }
            }
        }

        // ---- identity / error banners --------------------------------------
        Label {
            visible: false
            Layout.fillWidth: true
            objectName: "applyBlockedPolicyNote"
            text: "APPLY blocked — H2 (hardware write policy, not channel H2): physical writes are NOT_REQUESTED in Q1."
            color: "#f2b8b5"; font.pixelSize: 11
        }
        Rectangle {
            Layout.fillWidth: true
            visible: backend.demoSourceLabel !== ""
            implicitHeight: visible ? 26 : 0
            color: "#3d2c5a"
            Text {
                anchors.centerIn: parent
                objectName: "demoBannerText"
                text: backend.demoSourceLabel + " — labelled fixture state, never hardware"
                color: "#d9c8ff"; font.pixelSize: 12; font.bold: true
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: backend.simulated
            implicitHeight: visible ? 26 : 0
            color: "#4a3a12"
            Text {
                anchors.centerIn: parent
                objectName: "simulatorBannerText"
                text: "SIMULATOR — FIXTURE DATA, NOT HARDWARE"
                color: "#ffd97a"; font.pixelSize: 13; font.bold: true
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: backend.connected && !backend.simulated && backend.demoSourceLabel === ""
            implicitHeight: visible ? 24 : 0
            color: "#1e3324"
            Text {
                anchors.centerIn: parent
                objectName: "realBannerText"
                width: parent.width - 16
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: "REAL USB HID — read-only snapshot; edits go to draft only. Source: "
                      + (backend.source !== "" ? backend.source : "unknown")
                      + " · transport: " + (backend.transport !== "" ? backend.transport : "unknown")
                color: "#a9dfb4"; font.pixelSize: 12
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: !backend.connected
            implicitHeight: 30
            color: "#20242c"
            Text {
                anchors.centerIn: parent
                width: parent.width - 24
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                objectName: "disconnectedBannerText"
                text: backend.busy ? "Working… (bridge calls run on the worker thread; the UI never blocks)"
                      : (backend.connectionError !== ""
                         ? ("Not connected — " + backend.connectionState + ": " + backend.connectionError + " (no fallback to simulator)")
                         : "Not connected — choose Simulator (fixtures) or Real USB HID, then Connect. Nothing connects automatically.")
                color: "#aeb7c4"; font.pixelSize: 12
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: backend.lastErrorCode !== ""
            implicitHeight: visible ? 28 : 0
            color: "#3a1d1d"
            Text {
                anchors.centerIn: parent
                width: parent.width - 24
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                objectName: "q1ErrorBannerText"
                text: "Last Q1 result: " + backend.lastErrorCode + " — " + backend.lastErrorMessage
                color: "#f2b8b5"; font.pixelSize: 11; font.bold: true
            }
        }

        // ---- H1–H10 channel strip (persistent) -----------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 76
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.topMargin: 6
            color: "#1c2027"; radius: 4
            objectName: "channelStrip"
            RowLayout {
                anchors.fill: parent
                anchors.margins: 6
                spacing: 6
                Repeater {
                    model: 10
                    delegate: Button {
                        required property int index
                        objectName: "channelButton_" + root.chLabel(index)
                        Accessible.name: "Select channel " + root.chLabel(index)
                                         + (index === 8 ? " Sub (owner-observed label)" : index === 9 ? " Center (owner-observed label)" : "")
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        highlighted: backend.selectedChannel === index
                        enabled: backend.connected
                        background: Rectangle {
                            radius: 4
                            color: backend.selectedChannel === index ? "#2a4a63" : "#232830"
                            border.color: backend.selectedChannel === index ? root.channelColors[index] : "#343b46"
                            border.width: backend.selectedChannel === index ? 2 : 1
                            Rectangle {
                                width: 8; height: 8; radius: 4
                                anchors { left: parent.left; top: parent.top; margins: 5 }
                                color: root.channelColors[index]
                            }
                            Rectangle {
                                visible: root.perChannelDirty(index)
                                width: 8; height: 8; radius: 4
                                anchors { right: parent.right; top: parent.top; margins: 5 }
                                color: "#ffd97a"
                            }
                        }
                        contentItem: Column {
                            spacing: 1
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: root.chLabel(index)
                                color: "#e8edf3"; font.pixelSize: 15; font.bold: true
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: root.chGain(index) + " · " + root.chState(index)
                                color: "#9aa4b2"; font.pixelSize: 11
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                visible: index === 8 || index === 9
                                text: index === 8 ? "Sub (owner-observed)" : "Center (owner-observed)"
                                color: "#c9a227"; font.pixelSize: 10
                            }
                        }
                        ToolTip.visible: hovered
                        ToolTip.text: "Select " + root.chLabel(index) + " — editor and graph update immediately (generation-checked)."
                        onClicked: { backend.selectChannel(index); root.cursorPoint = null; root.graphBand = -1; }
                    }
                }
            }
        }

        // ---- workspace tabs ---------------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 38
            color: "#1a1e25"
            objectName: "workspaceTabs"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 12
                spacing: 6
                Repeater {
                    model: ["Tuning", "Routing", "Time Alignment", "Presets / Backup", "Measurement / Auto EQ / Auto TA", "Diagnostics"]
                    delegate: Button {
                        required property int index
                        required property string modelData
                        objectName: "tabButton_" + index
                        Accessible.name: modelData + " workspace"
                        text: modelData
                        highlighted: root.currentTab === index
                        onClicked: root.currentTab = index
                        onActiveFocusChanged: if (activeFocus) root.currentTab = index
                    }
                }
                Item { Layout.fillWidth: true }
                Button {
                    text: "⟲ Undo"
                    objectName: "undoButton"
                    Accessible.name: "Undo draft edit"
                    enabled: root.hasDraft && backend.undoDepth > 0
                    ToolTip.visible: hovered
                    ToolTip.text: "Undo last draft edit (depth " + backend.undoDepth + "). Draft only."
                    onClicked: root.q1Cmd("undo_draft", {})
                }
                Button {
                    text: "⟳ Redo"
                    objectName: "redoButton"
                    Accessible.name: "Redo draft edit"
                    enabled: root.hasDraft && backend.redoDepth > 0
                    ToolTip.visible: hovered
                    ToolTip.text: "Redo draft edit (depth " + backend.redoDepth + "). Draft only."
                    onClicked: root.q1Cmd("redo_draft", {})
                }
                Button {
                    text: "APPLY blocked ⛔"
                    objectName: "applyBlockedButton"
                    Accessible.name: "Apply to device (blocked — H2 hardware write policy, not channel H2)"
                    ToolTip.visible: hovered
                    ToolTip.text: "APPLY blocked — H2 (hardware write policy, not channel H2). Pressing asks Rust to refuse with E_H2_NOT_REQUESTED; there is no write path."
                    onClicked: backend.requestBlockedApply()
                }
            }
        }

        // ---- workspaces --------------------------------------------------------
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.currentTab
            TuningWorkspace {}
            RoutingWorkspace {}
            TimeAlignmentWorkspace {}
            PresetsWorkspace {}
            MeasurementWorkspace {}
            DiagnosticsWorkspace {}
        }

        // ---- status bar ---------------------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 26
            color: "#1c2027"
            objectName: "statusBar"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 10
                Label {
                    objectName: "statusBarLabel"
                    text: backend.statusMessage
                    color: "#aeb7c4"; font.pixelSize: 11
                    elide: Text.ElideRight; Layout.fillWidth: true
                }
                Label {
                    objectName: "statusBarIdentity"
                    text: "VID:PID " + (backend.vidPid !== "" ? backend.vidPid : "—")
                          + "  ·  " + (backend.transport !== "" ? backend.transport : "no transport")
                          + "  ·  FW " + (backend.firmware !== "" ? backend.firmware : "unknown")
                          + "  ·  " + root.sourceLabel
                    color: "#9aa4b2"; font.pixelSize: 11
                }
                Label {
                    objectName: "statusBarBusy"
                    text: backend.busy ? "working…" : "draft-only · no hardware write path"
                    color: "#9aa4b2"; font.pixelSize: 11
                }
            }
        }
    }

    Timer {
        id: smokeTimer
        interval: 500
        repeat: true
        running: root.smokeScenario !== "" || root.smokeChannel >= 0
        onTriggered: root.advanceSmoke()
    }

    // =========================================================================
    // StepField: numeric field + explicit −/+ steppers. TextField-based (no
    // SpinBox indicator overlay) so full values ("16000", "1.07 oct") always
    // render; wheel-over-unfocused never changes a value here.
    // intValue is scaled: value = intValue / scale (scale 1, 10 or 100).
    // =========================================================================
    component StepField: RowLayout {
        id: stepField
        property string fieldName: ""
        property string accessibleLabel: ""
        property int intValue: 0
        property int minV: 0
        property int maxV: 999999
        property int stepV: 1
        property int scaleV: 1
        property int fieldWidth: 92
        property int btnWidth: 28
        property string unitSuffix: ""
        property bool fieldEnabled: true
        signal edited(int value)
        function fmt(v) {
            var r = v / stepField.scaleV;
            var txt = stepField.scaleV === 1 ? String(Math.round(r))
                        : stepField.scaleV === 10 ? r.toFixed(1) : r.toFixed(2);
            return txt + stepField.unitSuffix;
        }
        function commit(v) {
            var clamped = Math.max(stepField.minV, Math.min(stepField.maxV, Math.round(v)));
            stepField.intValue = clamped;
            tf.text = stepField.fmt(clamped);
            stepField.edited(clamped);
        }
        spacing: 2
        Button {
            objectName: stepField.fieldName + "_dec"
            Accessible.name: "Decrease " + stepField.accessibleLabel
            text: "−"
            Layout.preferredWidth: stepField.btnWidth
            Layout.preferredHeight: 28
            Layout.alignment: Qt.AlignVCenter
            enabled: stepField.fieldEnabled && stepField.intValue > stepField.minV
            onClicked: stepField.commit(stepField.intValue - stepField.stepV)
        }
        TextField {
            id: tf
            objectName: stepField.fieldName
            Accessible.name: stepField.accessibleLabel
            Layout.preferredWidth: stepField.fieldWidth
            Layout.minimumWidth: stepField.fieldWidth
            Layout.preferredHeight: 28
            Layout.alignment: Qt.AlignVCenter
            enabled: stepField.fieldEnabled
            text: stepField.fmt(stepField.intValue)
            font.pixelSize: 12
            selectByMouse: true
            onEditingFinished: {
                var cleaned = String(text).replace(/[^0-9.\-]/g, "");
                var n = parseFloat(cleaned);
                if (!isNaN(n)) stepField.commit(n * stepField.scaleV);
                else text = stepField.fmt(stepField.intValue);
            }
            Keys.onDownPressed: stepField.commit(stepField.intValue - stepField.stepV)
            Keys.onUpPressed: stepField.commit(stepField.intValue + stepField.stepV)
        }
        Button {
            objectName: stepField.fieldName + "_inc"
            Accessible.name: "Increase " + stepField.accessibleLabel
            text: "+"
            Layout.preferredWidth: stepField.btnWidth
            Layout.preferredHeight: 28
            Layout.alignment: Qt.AlignVCenter
            enabled: stepField.fieldEnabled && stepField.intValue < stepField.maxV
            onClicked: stepField.commit(stepField.intValue + stepField.stepV)
        }
    }

    // TippedText: wrapping label with a styled dark tooltip on hover (for
    // read-only power/policy notes that are Controls-external rectangles).
    component TippedText: Rectangle {
        id: tipped
        property string mainText: ""
        property string tipText: ""
        property int textSize: 11
        property color textColor: "#d7dce4"
        property bool boldText: false
        property color bgColor: "transparent"
        property color borderCol: "transparent"
        color: bgColor
        border.color: borderCol
        radius: 3
        implicitHeight: tipMain.implicitHeight + 8
        Label {
            id: tipMain
            anchors.fill: parent
            anchors.margins: 4
            text: tipped.mainText
            color: tipped.textColor
            font.pixelSize: tipped.textSize
            font.bold: tipped.boldText
            wrapMode: Text.Wrap
            verticalAlignment: Text.AlignVCenter
        }
        MouseArea {
            id: tipHover
            anchors.fill: parent
            hoverEnabled: true
        }
        Rectangle {
            id: tipBox
            visible: tipHover.containsMouse && tipped.tipText !== ""
            z: 100
            anchors { left: parent.left; top: parent.bottom; topMargin: 2 }
            width: Math.min(540, Math.max(220, parent.width))
            height: tipLabel.implicitHeight + 12
            color: "#11151b"; border.color: "#7fb2d9"; radius: 4
            Label {
                id: tipLabel
                anchors.fill: parent
                anchors.margins: 6
                text: tipped.tipText
                color: "#e8edf3"; font.pixelSize: 11; wrapMode: Text.Wrap
            }
        }
    }

    // =========================================================================
    // Tuning workspace: graph + PEQ table + crossover + levels
    // =========================================================================
    component TuningWorkspace: ColumnLayout {
        spacing: 6
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.topMargin: 6; Layout.bottomMargin: 8
            spacing: 8

            // Graph panel: fills the leftover width (editor keeps its own
            // preferred width below) so the canvas — and its right-edge
            // 10k/20k labels — are never squeezed out at 1280×720.
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true; Layout.minimumWidth: 400
                color: "#1c2027"; radius: 4
                clip: true
                objectName: "responsePanel"
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 4
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            objectName: "responseTitle"
                            text: "Frequency response — " + (backend.selectedChannel >= 0 ? root.chLabel(backend.selectedChannel) : "no channel")
                            color: "#e8edf3"; font.pixelSize: 13; font.bold: true
                            wrapMode: Text.Wrap; Layout.fillWidth: true
                        }
                    }
                    // Q1-03d: legend on its own full-width row(s) under the
                    // title (was squeezed beside the title and elided to
                    // "... grey das" at 1280). Wraps instead of eliding, so
                    // the full trace-colour mapping stays visible.
                    Label {
                        objectName: "graphLegendFallback"
                        visible: root.width < 1500
                        text: "Traces: thick channel-colour = combined (draft) · blue = PEQ · green = HPF · purple = LPF · grey dashed = snapshot · ● = PEQ band"
                        color: "#9aa4b2"; font.pixelSize: 11
                        wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Label {
                        objectName: "graphLegend"
                        visible: root.width >= 1500
                        text: "Traces: thick channel-colour = combined (draft) · thin blue = PEQ · green = HPF · purple = LPF · grey dashed = snapshot · ● band (drag or use table)"
                        color: "#9aa4b2"; font.pixelSize: 11
                        wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Label { text: "Traces:"; color: "#9aa4b2"; font.pixelSize: 11 }
                        CheckBox {
                            objectName: "traceCombinedToggle"; text: "combined"; checked: root.showCombined
                            Accessible.name: "Show combined nominal trace"; font.pixelSize: 11
                            onToggled: root.showCombined = checked
                        }
                        CheckBox {
                            objectName: "tracePeqToggle"; text: "PEQ"; checked: root.showPeq
                            Accessible.name: "Show PEQ trace"; font.pixelSize: 11
                            onToggled: root.showPeq = checked
                        }
                        CheckBox {
                            objectName: "traceHpfToggle"; text: "HPF"; checked: root.showHpf
                            Accessible.name: "Show HPF trace"
                            font.pixelSize: 11
                            // Q1-07 Medium-3: no decoded HPF cutoff -> no
                            // trace to show; disable with the reason.
                            enabled: { var r = (root.selData() && root.selData().response); return !!(r && r.hpf_present === true); }
                            opacity: enabled ? 1.0 : 0.45
                            ToolTip.visible: hovered && !enabled
                            ToolTip.text: "HPF trace unavailable: no decoded HPF cutoff for this channel (excluded, never synthesised)"
                            onToggled: root.showHpf = checked
                        }
                        CheckBox {
                            objectName: "traceLpfToggle"; text: "LPF"; checked: root.showLpf
                            Accessible.name: "Show LPF trace"
                            font.pixelSize: 11
                            enabled: { var r = (root.selData() && root.selData().response); return !!(r && r.lpf_present === true); }
                            opacity: enabled ? 1.0 : 0.45
                            ToolTip.visible: hovered && !enabled
                            ToolTip.text: "LPF trace unavailable: no decoded LPF cutoff for this channel (excluded, never synthesised)"
                            onToggled: root.showLpf = checked
                        }
                        CheckBox {
                            objectName: "traceSnapshotToggle"; text: "snapshot"; checked: root.showSnapshot
                            Accessible.name: "Show snapshot (live) trace"; font.pixelSize: 11
                            onToggled: root.showSnapshot = checked
                        }
                        CheckBox {
                            objectName: "traceDraftToggle"; text: "draft"; checked: root.showDraft
                            Accessible.name: "Show draft trace"; font.pixelSize: 11
                            onToggled: root.showDraft = checked
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        objectName: "responseCaption"
                        text: {
                            var ch = root.selData();
                            var resp = (ch && ch.response) ? ch.response : null;
                            var base = "NOMINAL MODEL (Rust) — NOT MEASURED  ·  "
                                + (resp && resp.sample_rate_status === "assumed_48000_not_verified"
                                   ? "Fs 48 kHz ASSUMED (not verified)" : "Fs assumption: see metadata");
                            if (resp && resp.combined_status === "partial_excludes_unknown_crossover") {
                                var absent = [];
                                if (resp.hpf_present !== true) absent.push("HPF");
                                if (resp.lpf_present !== true) absent.push("LPF");
                                base += "  ·  PARTIAL: " + (absent.length ? absent.join("/") + " trace(s) unavailable (cutoff unknown, excluded)" : "unknown crossover components excluded");
                            }
                            if (resp && resp.excluded_components && resp.excluded_components.length > 0)
                                base += "  ·  excl: " + resp.excluded_components.length + " component(s)";
                            return base;
                        }
                        color: "#e8c96a"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap
                        maximumLineCount: 3; elide: Text.ElideRight
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        Label {
                            objectName: "cursorReadout"
                            text: root.cursorPoint
                                  ? ("cursor: " + root.fmtHz(root.cursorPoint.freq) + " · " + root.fmtDb(root.cursorPoint.db))
                                  : "cursor: move over graph (keyboard: focus graph, arrows move read-only cursor)"
                            color: "#9be15d"; font.pixelSize: 11
                        }
                        Item { Layout.fillWidth: true }
                        Button {
                            text: "Zoom +"; objectName: "zoomInButton"; Accessible.name: "Zoom frequency axis in"
                            enabled: root.freqZoom < 4
                            onClicked: root.freqZoom = Math.min(4, root.freqZoom * 1.5)
                        }
                        Button {
                            text: "Zoom −"; objectName: "zoomOutButton"; Accessible.name: "Zoom frequency axis out"
                            enabled: root.freqZoom > 1
                            onClicked: root.freqZoom = Math.max(1, root.freqZoom / 1.5)
                        }
                        Button {
                            text: "Reset view"; objectName: "zoomResetButton"; Accessible.name: "Reset graph view"
                            onClicked: { root.freqZoom = 1.0; root.cursorPoint = null; }
                        }
                    }
                    ResponseCanvas {
                        Layout.fillWidth: true; Layout.fillHeight: true
                        Layout.minimumHeight: root.width >= 1500 ? 200 : 120
                    }
                    Label {
                        Layout.fillWidth: true
                        objectName: "graphNote"
                        text: "Drag a ● band handle to change its gain (bounded −60…+60 dB candidate range, draft only, generation-checked); the PEQ table is the precise numeric alternative. Snapshot (thin) vs draft (bright) comparison is shown when both are enabled."
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
                    }
                }
            }

            // Editor column: crossover + levels; PEQ table lives in the
            // bottom panel (below). This row keeps graph + editor visible.
            Rectangle {
                Layout.preferredWidth: root.width >= 1500 ? 560 : 480
                Layout.fillHeight: true
                color: "#1c2027"; radius: 4
                clip: true
                objectName: "detailPanel"
                // Q1-03d: always-on vertical scrollbar (14px lane reserved
                // by contentWidth) so the lower editor rows are a visible
                // scroll cue, not a silent cut at the panel edge.
                ScrollView {
                    anchors.fill: parent
                    anchors.margins: 8
                    contentWidth: availableWidth - 18
                    contentHeight: editorCol.implicitHeight
                    ScrollBar.vertical: ScrollBar {
                        policy: ScrollBar.AlwaysOn; width: 14
                        objectName: "detailScrollBar"
                    }
                    ColumnLayout {
                        id: editorCol
                        width: parent.width
                        spacing: 6
                        Label {
                            objectName: "detailChannel"
                            text: {
                                var ch = root.selData();
                                if (!ch) return "No channel selected";
                                var name = root.chLabel(backend.selectedChannel);
                                if (backend.selectedChannel === 8) name += " — Sub (owner-observed label)";
                                if (backend.selectedChannel === 9) name += " — Center (owner-observed label)";
                                return name + "  ·  " + (root.hasDraft ? "draft editor" : "read-only (no draft)");
                            }
                            color: "#7fb2d9"; font.pixelSize: 13; font.bold: true; wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Label {
                            objectName: "detailStatusLine"
                            text: root.selData()
                                  ? ("data: " + (root.selData().data_status || "unknown")
                                     + "  ·  response: " + ((root.selData().response || {}).model_status || "unknown")
                                     + "  ·  source: " + ((root.selData().response || {}).source || "—"))
                                  : "unknown — connect first"
                            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }

                        // --- crossover ---
                        Rectangle {
                            Layout.fillWidth: true; implicitHeight: xoCol.implicitHeight + 12
                            color: "#20242c"; radius: 4
                            ColumnLayout {
                                id: xoCol
                                anchors.fill: parent; anchors.margins: 6
                                spacing: 4
                                Label { text: "Crossover (cutoff Hz only — family/slope unsupported)"; color: "#e8edf3"; font.pixelSize: 12; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                RowLayout {
                                    spacing: 6
                                    Label { text: "HPF"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 34 }
                                    StepField {
                                        id: hpfSpin
                                        fieldName: "hpfSpin"
                                        accessibleLabel: "High-pass cutoff frequency in hertz"
                                        intValue: root.selData() && root.selData().hpf_freq_hz ? root.selData().hpf_freq_hz : 1
                                        minV: 1; maxV: 20000; stepV: 5; scaleV: 1
                                        fieldWidth: root.width >= 1500 ? 150 : 132
                                        fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                        onEdited: function(v) {
                                            var ch = root.selData();
                                            if (ch)
                                                backend.setCrossover(root.chLabel(backend.selectedChannel), v,
                                                                     ch.lpf_freq_hz || 20000, backend.q1Generation);
                                        }
                                    }
                                    Label {
                                        objectName: "hpfFamilyNote"
                                        text: root.fmtHz(root.selData() ? root.selData().hpf_freq_hz : null) + "  family/slope: unsupported (UNKNOWN)"
                                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                                    }
                                }
                                RowLayout {
                                    spacing: 6
                                    Label { text: "LPF"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 34 }
                                    StepField {
                                        id: lpfSpin
                                        fieldName: "lpfSpin"
                                        accessibleLabel: "Low-pass cutoff frequency in hertz"
                                        intValue: root.selData() && root.selData().lpf_freq_hz ? root.selData().lpf_freq_hz : 20000
                                        minV: 1; maxV: 20000; stepV: 5; scaleV: 1
                                        fieldWidth: root.width >= 1500 ? 150 : 132
                                        fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                        onEdited: function(v) {
                                            var ch = root.selData();
                                            if (ch)
                                                backend.setCrossover(root.chLabel(backend.selectedChannel),
                                                                     ch.hpf_freq_hz || 1, v, backend.q1Generation);
                                        }
                                    }
                                    Label {
                                        objectName: "lpfFamilyNote"
                                        text: root.fmtHz(root.selData() ? root.selData().lpf_freq_hz : null) + "  type codes preserved raw"
                                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                                    }
                                }
                            }
                        }

                        // --- levels ---
                        Rectangle {
                            Layout.fillWidth: true; implicitHeight: lvlCol.implicitHeight + 12
                            color: "#20242c"; radius: 4
                            ColumnLayout {
                                id: lvlCol
                                anchors.fill: parent; anchors.margins: 6
                                spacing: 4
                                Label { text: "Output levels & time alignment (raw)"; color: "#e8edf3"; font.pixelSize: 12; font.bold: true }
                                RowLayout {
                                    spacing: 8
                                    CheckBox {
                                        id: enableBox
                                        objectName: "enableCheck"
                                        Accessible.name: "Channel enabled (single byte; mute is its inverse)"
                                        text: "Enabled"
                                        checked: !!(root.selData() && root.selData().enabled)
                                        enabled: root.hasDraft && root.isDecoded(root.selData())
                                        onToggled: {
                                            var ch = root.selData();
                                            if (ch)
                                                backend.setOutput(root.chLabel(backend.selectedChannel), checked,
                                                                  !!ch.inverted, ch.gain_db !== null && ch.gain_db !== undefined ? ch.gain_db : 0,
                                                                  backend.q1Generation);
                                        }
                                    }
                                    Label {
                                        text: root.selData() && root.selData().muted !== null && root.selData().muted !== undefined
                                              ? (root.selData().muted ? "muted (enable byte 0)" : "audible (enable byte 1)")
                                              : "mute unknown"
                                        color: "#9aa4b2"; font.pixelSize: 11
                                    }
                                    CheckBox {
                                        id: polarityBox
                                        objectName: "polarityCheck"
                                        Accessible.name: "Polarity inverted (Normal/Reverse switch, not arbitrary phase)"
                                        text: "Polarity inverted"
                                        checked: !!(root.selData() && root.selData().inverted)
                                        enabled: root.hasDraft && root.isDecoded(root.selData())
                                        onToggled: {
                                            var ch = root.selData();
                                            if (ch)
                                                backend.setOutput(root.chLabel(backend.selectedChannel), !!ch.enabled,
                                                                  checked, ch.gain_db !== null && ch.gain_db !== undefined ? ch.gain_db : 0,
                                                                  backend.q1Generation);
                                        }
                                    }
                                }
                                RowLayout {
                                    spacing: 6
                                    Label { text: "Gain"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 34 }
                                    StepField {
                                        id: gainSpin
                                        fieldName: "gainSpin"
                                        accessibleLabel: "Output gain in decibels, verified window minus 12 to 0"
                                        intValue: root.selData() && root.selData().gain_db !== null && root.selData().gain_db !== undefined
                                                  ? Math.round(root.selData().gain_db * 10) : 0
                                        minV: -120; maxV: 0; stepV: 1; scaleV: 10
                                        fieldWidth: 88
                                        fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                        onEdited: function(v) {
                                            var ch = root.selData();
                                            if (ch)
                                                backend.setOutput(root.chLabel(backend.selectedChannel), !!ch.enabled,
                                                                  !!ch.inverted, v / 10.0, backend.q1Generation);
                                        }
                                    }
                                    Label {
                                        objectName: "gainWindowNote"
                                        text: "dB · verified window −12.0…0.0 only (raw 480–600)"
                                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                                    }
                                    Label { text: root.fmtDb(root.selData() ? root.selData().gain_db : null); color: "#d7dce4"; font.pixelSize: 11 }
                                }
                                RowLayout {
                                    spacing: 6
                                    Label { text: "Delay raw"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 64 }
                                    StepField {
                                        id: delaySpin
                                        fieldName: "delaySpin"
                                        accessibleLabel: "Delay raw value (provisional encoding)"
                                        intValue: (root.selData() && root.selData().delay && root.selData().delay.raw !== null
                                                   && root.selData().delay.raw !== undefined) ? root.selData().delay.raw : 0
                                        minV: 0; maxV: 65535; stepV: 1; scaleV: 1
                                        fieldWidth: 96
                                        fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                        onEdited: function(v) {
                                            backend.setDelayRawProvisional(
                                                root.chLabel(backend.selectedChannel), v, backend.q1Generation);
                                        }
                                    }
                                    Label {
                                        text: "⚠ raw/48000 encoding INFERRED/provisional; H3-tested {0,5,10,20}; max delay UNKNOWN"
                                        color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                                    }
                                }
                                Label {
                                    text: "Limiter/unknown records (r34–r36): preserved raw, never writable controls."
                                    color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                                }
                            }
                        }

                        // --- draft actions ---
                        RowLayout {
                            spacing: 6
                            Layout.fillWidth: true
                            Button {
                                text: "Revert channel"
                                objectName: "revertChannelButton"
                                Accessible.name: "Revert selected channel draft to snapshot"
                                enabled: root.hasDraft && backend.selectedChannel >= 0
                                onClicked: root.q1Cmd("revert_draft", { channel: root.chLabel(backend.selectedChannel) })
                            }
                            Button {
                                text: "Revert all"
                                objectName: "revertAllButton"
                                Accessible.name: "Revert all draft channels to snapshot"
                                enabled: root.hasDraft
                                onClicked: root.q1Cmd("revert_draft", { all: true })
                            }
                            Button {
                                text: "Reset draft"
                                objectName: "resetDraftButton"
                                Accessible.name: "Reset draft to snapshot"
                                enabled: root.hasDraft
                                onClicked: root.q1Cmd("reset_draft", {})
                            }
                        }
                        RowLayout {
                            spacing: 6
                            Layout.fillWidth: true
                            Label { text: "Copy to:"; color: "#9aa4b2"; font.pixelSize: 11 }
                            ComboBox {
                                id: copyTarget
                                objectName: "copyTargetCombo"
                                Accessible.name: "Copy target channel"
                                Layout.preferredWidth: 90
                                model: root.channelNames
                                currentIndex: Math.min(9, backend.selectedChannel + 1)
                            }
                            Button {
                                text: "Copy channel (explicit pair)"
                                objectName: "copyChannelButton"
                                Accessible.name: "Copy selected channel settings to target channel in draft"
                                enabled: root.hasDraft && backend.selectedChannel >= 0 && copyTarget.currentIndex !== backend.selectedChannel
                                onClicked: root.q1Cmd("copy_channel", {
                                                      from_channel: root.chLabel(backend.selectedChannel),
                                                      to_channel: root.chLabel(copyTarget.currentIndex),
                                                      fields: ["peq", "crossover", "output", "routing"] })
                            }
                        }
                        Label {
                            objectName: "copyNoteLabel"
                            text: "Copy is an explicit pair only; unknown bytes of the target are preserved. Draft only."
                            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                        }
                        Label {
                            objectName: "dirtySummaryLabel"
                            text: {
                                if (!root.hasDraft) return "Draft: none — connect (snapshot creates the draft).";
                                var parts = [];
                                if (root.q1 && root.q1.draft && root.q1.draft.per_channel_changed_fields) {
                                    var arr = root.q1.draft.per_channel_changed_fields;
                                    for (var i = 0; i < arr.length; i++)
                                        if (arr[i].dirty) parts.push(arr[i].channel + ": " + arr[i].changed_fields.join(", "));
                                }
                                return "Dirty (" + backend.dirtyCount + "): " + (parts.length ? parts.join("  ·  ") : "clean")
                                       + "  ·  undo " + backend.undoDepth + " / redo " + backend.redoDepth;
                            }
                            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                        }


                        // --- PEQ table: see bottom panel below ---
                    }
                }
            }
        }

            // --- PEQ bottom panel: proper ListView, sticky header, visible scrollbar ---
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: root.width >= 1500 ? 430 : 235
                Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
                color: "#1c2027"; radius: 4
                objectName: "peqPanel"
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 6
                    spacing: 3
                    Label {
                        text: "PEQ — 31 bands · freq 20–20000 Hz · gain −60…+60 dB · BW shown as octaves (raw·0.01+0.05); Q derived. Bypass unsupported. Scroll ▾ — band 30 of 31 reachable."
                        color: "#e8edf3"; font.pixelSize: 12; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        Label { text: "#"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 34 }
                        Label { text: "Freq (Hz)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: (root.width >= 1500 ? 112 : 96) + 56 }
                        Label { text: "Gain (dB)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 84 + 56 }
                        Label { text: "BW (oct)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 104 + 56 }
                        Label { text: "Q derived"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 72 }
                        Label { text: "Status"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 90 }
                        Label { text: "Graph"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 56 }
                    }
                    ListView {
                        id: peqListView
                        objectName: "peqListView"
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: (root.selData() && root.selData().peq) ? root.selData().peq : []
                        ScrollBar.vertical: ScrollBar {
                            policy: ScrollBar.AlwaysOn
                            width: 14
                        }
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            width: peqListView.width
                            height: 34
                            property var band: modelData
                            property int bandIdx: band.index !== undefined ? band.index : index
                            color: root.graphBand === bandIdx ? "#2a3d52" : (index % 2 === 0 ? "#1f242e" : "#1c2027")
                            radius: 3
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 2; anchors.rightMargin: 16
                                spacing: 6
                                Label {
                                    text: "#" + bandIdx
                                    color: root.graphBand === bandIdx ? "#ffd97a" : "#c3ccd8"
                                    font.pixelSize: 11; font.bold: root.graphBand === bandIdx
                                    Layout.preferredWidth: 34
                                }
                                StepField {
                                    fieldName: "peqFreqSpin_" + index
                                    accessibleLabel: "PEQ band " + index + " frequency in hertz"
                                    intValue: band.freq_hz !== null && band.freq_hz !== undefined ? Math.round(band.freq_hz) : 20
                                    minV: 20; maxV: 20000; stepV: 10; scaleV: 1
                                    fieldWidth: root.width >= 1500 ? 112 : 96
                                    fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                    onEdited: function(v) {
                                        backend.setPeqBand(root.chLabel(backend.selectedChannel), index,
                                                             v, band.gain_db || 0,
                                                             band.bandwidth_octaves || 1.0, backend.q1Generation);
                                    }
                                }
                                StepField {
                                    fieldName: "peqGainSpin_" + index
                                    accessibleLabel: "PEQ band " + index + " gain in decibels"
                                    intValue: band.gain_db !== null && band.gain_db !== undefined ? Math.round(band.gain_db * 10) : 0
                                    minV: -600; maxV: 600; stepV: 1; scaleV: 10
                                    fieldWidth: 84
                                    fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                    onEdited: function(v) {
                                        backend.setPeqBand(root.chLabel(backend.selectedChannel), index,
                                                             band.freq_hz || 1000, v / 10.0,
                                                             band.bandwidth_octaves || 1.0, backend.q1Generation);
                                    }
                                }
                                StepField {
                                    fieldName: "peqBwSpin_" + index
                                    accessibleLabel: "PEQ band " + index + " bandwidth in octaves"
                                    intValue: band.bandwidth_octaves !== null && band.bandwidth_octaves !== undefined
                                              ? Math.round(band.bandwidth_octaves * 100) : 100
                                    minV: 5; maxV: 1005; stepV: 5; scaleV: 100; unitSuffix: " oct"
                                    fieldWidth: 104
                                    fieldEnabled: root.hasDraft && root.isDecoded(root.selData())
                                    onEdited: function(v) {
                                        backend.setPeqBand(root.chLabel(backend.selectedChannel), index,
                                                             band.freq_hz || 1000, band.gain_db || 0,
                                                             v / 100.0, backend.q1Generation);
                                    }
                                }
                                Label {
                                    text: band.q !== null && band.q !== undefined ? Number(band.q).toFixed(2) : "—"
                                    color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 56
                                }
                                Label {
                                    text: band.status || "unknown"
                                    color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 90; elide: Text.ElideRight
                                }
                                Item { Layout.fillWidth: true }
                                Button {
                                    text: "graph"
                                    objectName: "peqGraphSelect_" + index
                                    Accessible.name: "Select PEQ band " + index + " in the graph"
                                    Layout.preferredWidth: 56; Layout.preferredHeight: 28
                                    highlighted: root.graphBand === bandIdx
                                    enabled: band.freq_hz !== null && band.freq_hz !== undefined
                                    onClicked: root.graphBand = (band.index !== undefined ? band.index : index)
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                z: -1
                                onClicked: root.graphBand = bandIdx
                            }
                        }
                    }
                    Label {
                        visible: !root.selData() || !root.selData().peq || root.selData().peq.length === 0
                        text: "PEQ data unavailable (connect and take a snapshot; unknown channels are never shown as zeros)."
                        color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                }
            }
    }

    // =========================================================================
    // Response canvas (Rust traces only; drag edits gain via Backend)
    // =========================================================================
    component ResponseCanvas: Canvas {
        id: respCanvas
        objectName: "responseCanvas"
        property int axisFontPx: 11
        property int labelBottom: 0
        clip: true
        focus: false
        Accessible.role: Accessible.Graphic
        Accessible.name: "Nominal frequency response graph. Arrow keys move the cursor readout; band handles are edited in the PEQ table."
        property var dragBand: -1
        property bool dragging: false
        // Q1-03c geometry hooks (updated in drawGraphs): extremes of the
        // painted x-axis tick labels, so QtTest can assert no clipping.
        property real labelRight: 0
        onPaint: drawGraphs()
        Component.onCompleted: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Connections {
            target: root
            function onQ1Changed() { respCanvas.requestPaint(); }
            function onFreqZoomChanged() { respCanvas.requestPaint(); }
            function onShowCombinedChanged() { respCanvas.requestPaint(); }
            function onShowPeqChanged() { respCanvas.requestPaint(); }
            function onShowHpfChanged() { respCanvas.requestPaint(); }
            function onShowLpfChanged() { respCanvas.requestPaint(); }
            function onShowSnapshotChanged() { respCanvas.requestPaint(); }
            function onShowDraftChanged() { respCanvas.requestPaint(); }
            function onCursorPointChanged() { respCanvas.requestPaint(); }
            function onGraphBandChanged() { respCanvas.requestPaint(); }
        }
        Connections {
            target: backend
            function onSelectedChannelChanged() { respCanvas.requestPaint(); }
            function onSnapshotGenerationChanged() { respCanvas.requestPaint(); }
        }
        // Q1-03c: generous measured-ish gutters so endpoint labels and
        // crossover markers are never clipped. R leaves ≥28px for the
        // centred "20"/"20k" labels (½ label each side); L holds dB numbers
        // + "dB". B holds tick labels (15px) + the "Hz (log scale)" caption.
        function margins() { return { L: 52, R: 30, T: 18, B: 50 }; }
        function plotRect() {
            var m = margins();
            return { x: m.L, y: m.T, w: Math.max(10, width - m.L - m.R), h: Math.max(10, height - m.T - m.B) };
        }
        function freqRange() {
            var lo = 20 * Math.pow(1000, (root.freqZoom - 1) / (2 * root.freqZoom));
            var hi = 20000 / Math.pow(1000, (root.freqZoom - 1) / (2 * root.freqZoom));
            if (root.freqZoom <= 1) { lo = 20; hi = 20000; }
            return { lo: lo, hi: hi };
        }
        function xOf(f) {
            var r = freqRange(); var p = plotRect();
            return p.x + p.w * (Math.log(f / r.lo) / Math.log(r.hi / r.lo));
        }
        function freqAtX(px) {
            var r = freqRange(); var p = plotRect();
            var t = (px - p.x) / p.w;
            return r.lo * Math.pow(r.hi / r.lo, Math.max(0, Math.min(1, t)));
        }
        function yOf(db) {
            var p = plotRect();
            return p.y + p.h * (1 - (db + 24) / 48);
        }
        function dbAtY(py) {
            var p = plotRect();
            return 24 - 48 * ((py - p.y) / p.h);
        }
        function strokeTrace(ctx, freqs, values, style, lw, dash) {
            if (!values || values.length !== freqs.length || values.length < 2)
                return;
            ctx.strokeStyle = style;
            ctx.lineWidth = lw;
            ctx.setLineDash(dash || []);
            ctx.beginPath();
            for (var s = 0; s < values.length; s++) {
                var px = xOf(freqs[s]);
                var py = yOf(Math.max(-24, Math.min(24, values[s])));
                if (s === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
            }
            ctx.stroke();
            ctx.setLineDash([]);
        }
        function drawGraphs() {
            var ctx = getContext("2d");
            ctx.resetTransform();
            ctx.fillStyle = "#14171c";
            ctx.fillRect(0, 0, width, height);
            var p = plotRect();
            ctx.strokeStyle = "#2b313c"; ctx.lineWidth = 1;
            ctx.fillStyle = "#8b95a5"; ctx.font = "11px sans-serif";
            ctx.textAlign = "right";
            var dbSteps = [-24, -12, 0, 12, 24];
            for (var i = 0; i < dbSteps.length; i++) {
                var yy = yOf(dbSteps[i]);
                ctx.beginPath(); ctx.moveTo(p.x, yy); ctx.lineTo(p.x + p.w, yy); ctx.stroke();
                ctx.fillText(dbSteps[i] + "", p.x - 6, yy + 3);
            }
            ctx.strokeStyle = "#46536a";
            ctx.beginPath(); ctx.moveTo(p.x, yOf(0)); ctx.lineTo(p.x + p.w, yOf(0)); ctx.stroke();
            ctx.textAlign = "center";
            var r = freqRange();
            var marks = [];
            var allMarks = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
            for (var j = 0; j < allMarks.length; j++)
                if (allMarks[j] >= r.lo && allMarks[j] <= r.hi) marks.push(allMarks[j]);
            // Q1-03c: clamp every tick label centre into [p.x+14, p.x+p.w-14]
            // so the right-edge "20k" (and left-edge "20") render fully
            // inside the canvas instead of being clipped by the panel.
            respCanvas.labelBottom = 0;
            respCanvas.labelRight = 0;
            var tickBase = p.y + p.h + respCanvas.axisFontPx + 4;
            ctx.strokeStyle = "#2b313c";
            for (var k = 0; k < marks.length; k++) {
                var xx = xOf(marks[k]);
                ctx.beginPath(); ctx.moveTo(xx, p.y); ctx.lineTo(xx, p.y + p.h); ctx.stroke();
                var lab = marks[k] >= 1000 ? (marks[k] / 1000) + "k" : ("" + marks[k]);
                var lx = Math.max(p.x + 14, Math.min(p.x + p.w - 14, xx));
                ctx.fillText(lab, lx, tickBase);
                respCanvas.labelBottom = Math.max(respCanvas.labelBottom, tickBase);
                respCanvas.labelRight = Math.max(respCanvas.labelRight, lx + ctx.measureText(lab).width / 2);
            }
            ctx.fillText("Hz (log scale)", p.x + p.w / 2, height - 5);
            respCanvas.labelBottom = Math.max(respCanvas.labelBottom, height - 5);
            ctx.textAlign = "left";
            ctx.fillText("dB", 4, p.y + 2);

            var snapCh = root.snapData(backend.selectedChannel);
            var draftCh = (root.draftChannels.length === 10) ? root.draftChannels[backend.selectedChannel] : null;
            var shown = draftCh || snapCh;
            var resp = (shown && shown.response) ? shown.response : (snapCh && snapCh.response ? snapCh.response : null);
            if (!backend.connected || !resp || resp.model_status !== "nominal_unmeasured"
                || !resp.traces || !resp.frequencies_hz || resp.frequencies_hz.length < 2) {
                ctx.fillStyle = "#9aa4b2"; ctx.font = "13px sans-serif"; ctx.textAlign = "center";
                var why = !backend.connected ? "Connect to see the calculated response"
                    : (resp && resp.error ? ("Response unavailable: " + resp.error)
                    : "Response unavailable for selected channel (cause: " + ((resp && resp.model_status) || "unknown") + ")");
                ctx.fillText(why, width / 2, height / 2);
                return;
            }
            var freqs = resp.frequencies_hz;
            var traces = resp.traces;
            var accent = root.channelColors[Math.max(0, backend.selectedChannel)];

            // Snapshot (live device/fixture) underlay, thinner + dashed.
            var sresp = (snapCh && snapCh.response) ? snapCh.response : null;
            if (root.showSnapshot && sresp && sresp !== resp && sresp.traces && sresp.frequencies_hz
                && sresp.frequencies_hz.length === freqs.length) {
                if (root.showCombined)
                    strokeTrace(ctx, sresp.frequencies_hz, sresp.traces.combined_db, "#5a6b7d", 1, [4, 3]);
                if (root.showPeq)
                    strokeTrace(ctx, sresp.frequencies_hz, sresp.traces.peq_db, "#3d5468", 1, [4, 3]);
            }
            // Primary (draft when present, else snapshot) traces.
            if (root.showCombined)
                strokeTrace(ctx, freqs, traces.combined_db, accent, 2.5);
            if (root.showPeq)
                strokeTrace(ctx, freqs, traces.peq_db, "#3d7ea6", 1);
            // Q1-07 Medium-3: stroke HPF/LPF only when the cutoff was
            // actually decoded (absent traces are empty arrays, never a
            // flat 0 dB line).
            if (root.showHpf && resp.hpf_present === true && traces.hpf_db && traces.hpf_db.length > 1)
                strokeTrace(ctx, freqs, traces.hpf_db, "#9be15d", 1);
            if (root.showLpf && resp.lpf_present === true && traces.lpf_db && traces.lpf_db.length > 1)
                strokeTrace(ctx, freqs, traces.lpf_db, "#c792ea", 1);

            // Crossover markers.
            ctx.font = "11px sans-serif"; ctx.textAlign = "center";
            var markers = resp.crossover_markers || [];
            for (var mi = 0; mi < markers.length; mi++) {
                var mk = markers[mi];
                if (!mk || mk.freq_hz === null || mk.freq_hz === undefined) continue;
                var mx = xOf(mk.freq_hz);
                ctx.strokeStyle = "#c9a227";
                ctx.beginPath(); ctx.moveTo(mx, p.y); ctx.lineTo(mx, p.y + p.h); ctx.stroke();
                ctx.fillStyle = "#ffd97a";
                // Q1-03c: keep marker labels (e.g. LPF at 16 kHz) inside the
                // plot's right edge instead of centring them on the line.
                var mlx = Math.max(p.x + 16, Math.min(p.x + p.w - 16, mx));
                ctx.fillText(mk.kind === "hpf_cutoff" ? "HPF" : "LPF", mlx, p.y + 10);
            }
            // PEQ band handles (draft values; gain shown at handle).
            var peq = (shown && shown.peq) ? shown.peq : [];
            for (var b = 0; b < peq.length; b++) {
                var bd = peq[b];
                if (!bd || bd.freq_hz === null || bd.freq_hz === undefined
                    || bd.gain_db === null || bd.gain_db === undefined) continue;
                var bx = xOf(bd.freq_hz);
                var by = yOf(Math.max(-24, Math.min(24, bd.gain_db)));
                var isSel = root.graphBand === (bd.index !== undefined ? bd.index : b);
                ctx.fillStyle = isSel ? "#ffffff" : "#ffd97a";
                ctx.beginPath(); ctx.arc(bx, by, isSel ? 5 : 3.5, 0, Math.PI * 2); ctx.fill();
                if (isSel) {
                    ctx.fillStyle = "#ffd97a";
                    ctx.fillText("#" + b + " " + bd.gain_db + " dB", bx, by - 8);
                }
            }
            // Cursor crosshair.
            if (root.cursorPoint) {
                var cx = xOf(root.cursorPoint.freq);
                var cy = yOf(Math.max(-24, Math.min(24, root.cursorPoint.db)));
                ctx.strokeStyle = "#9be15d"; ctx.lineWidth = 1;
                ctx.beginPath(); ctx.moveTo(cx, p.y); ctx.lineTo(cx, p.y + p.h); ctx.stroke();
                ctx.beginPath(); ctx.moveTo(p.x, cy); ctx.lineTo(p.x + p.w, cy); ctx.stroke();
            }
        }
        Keys.onPressed: function (event) {
            var f = root.cursorPoint ? root.cursorPoint.freq : 1000;
            var db = root.cursorPoint ? root.cursorPoint.db : 0;
            if (event.key === Qt.Key_Left) { f = Math.max(20, f / 1.122); event.accepted = true; }
            else if (event.key === Qt.Key_Right) { f = Math.min(20000, f * 1.122); event.accepted = true; }
            else if (event.key === Qt.Key_Up) { db = Math.min(24, db + 0.5); event.accepted = true; }
            else if (event.key === Qt.Key_Down) { db = Math.max(-24, db - 0.5); event.accepted = true; }
            else return;
            root.cursorPoint = { freq: f, db: db };
        }
        MouseArea {
            id: graphMouse
            anchors.fill: parent
            cursorShape: respCanvas.dragging ? Qt.SizeVerCursor : Qt.CrossCursor
            onPressed: function (mouse) {
                respCanvas.forceActiveFocus();
                var ch = root.selData();
                var peq = (ch && ch.peq) ? ch.peq : [];
                var best = -1; var bestDist = 1e9;
                for (var b = 0; b < peq.length; b++) {
                    var bd = peq[b];
                    if (!bd || bd.freq_hz === null || bd.freq_hz === undefined
                        || bd.gain_db === null || bd.gain_db === undefined) continue;
                    var dx = respCanvas.xOf(bd.freq_hz) - mouse.x;
                    var dy = respCanvas.yOf(Math.max(-24, Math.min(24, bd.gain_db))) - mouse.y;
                    var d = dx * dx + dy * dy;
                    if (d < bestDist) { bestDist = d; best = b; }
                }
                if (best >= 0 && bestDist < 144) {
                    respCanvas.dragBand = best;
                    respCanvas.dragging = root.hasDraft;
                    root.graphBand = (peq[best].index !== undefined ? peq[best].index : best);
                }
                root.cursorPoint = { freq: respCanvas.freqAtX(mouse.x), db: respCanvas.dbAtY(mouse.y) };
            }
            onPositionChanged: function (mouse) {
                if (respCanvas.dragging && respCanvas.dragBand >= 0) {
                    var ch = root.selData();
                    var bd = ch && ch.peq ? ch.peq[respCanvas.dragBand] : null;
                    if (bd) {
                        var g = Math.max(-60, Math.min(60, respCanvas.dbAtY(mouse.y)));
                        backend.setPeqBand(root.chLabel(backend.selectedChannel), respCanvas.dragBand,
                                           bd.freq_hz || 1000, Math.round(g * 10) / 10,
                                           bd.bandwidth_octaves || 1.0, backend.q1Generation);
                    }
                } else {
                    root.cursorPoint = { freq: respCanvas.freqAtX(mouse.x), db: respCanvas.dbAtY(mouse.y) };
                }
            }
            onReleased: { respCanvas.dragging = false; respCanvas.dragBand = -1; }
            onCanceled: { respCanvas.dragging = false; respCanvas.dragBand = -1; }
        }
    }

    component CarSchematic: Item {
        // Original vector-style car interior (QML rectangles): trapezoid
        // cabin, windshield band at top, rear bench at bottom, front seats,
        // driver listening position, labelled speaker chips. Schematic —
        // explicitly not to scale (labelled in-panel).
        property var spots: [
            { ch: 9, x: 0.50, y: 0.16, name: "H10 Center" },
            { ch: 0, x: 0.10, y: 0.20, name: "H1 FL" }, { ch: 1, x: 0.90, y: 0.20, name: "H2 FR" },
            { ch: 2, x: 0.08, y: 0.44, name: "H3" }, { ch: 3, x: 0.92, y: 0.44, name: "H4" },
            { ch: 4, x: 0.08, y: 0.70, name: "H5 RL" }, { ch: 5, x: 0.92, y: 0.70, name: "H6 RR" },
            { ch: 6, x: 0.28, y: 0.92, name: "H7" }, { ch: 7, x: 0.72, y: 0.92, name: "H8" },
            { ch: 8, x: 0.50, y: 0.89, name: "H9 Sub" }
        ]
        Rectangle {
            anchors.fill: parent
            anchors.margins: 6
            radius: 28
            color: "#14171c"
            border.color: "#46536a"; border.width: 2
            // dashboard / windshield band (front of car at top)
            Rectangle {
                anchors { top: parent.top; left: parent.left; right: parent.right; margins: 10 }
                height: 22; radius: 11; color: "#2a3d52"; border.color: "#7fb2d9"
                Text {
                    anchors.centerIn: parent
                    text: "windshield / dash ▴ front"
                    color: "#9fc7e8"; font.pixelSize: 11; font.bold: true
                }
            }
            // A-pillars slanting inward toward dash (trapezoid cue)
            Rectangle {
                x: parent.width * 0.06; y: parent.height * 0.10
                width: 4; height: parent.height * 0.30; rotation: 18
                color: "#46536a"; radius: 2
            }
            Rectangle {
                anchors.right: parent.right
                x: parent.width * 0.94; y: parent.height * 0.10
                width: 4; height: parent.height * 0.30; rotation: -18
                color: "#46536a"; radius: 2
            }
            // centre console
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: parent.height * 0.42
                width: 46; height: parent.height * 0.20; radius: 8
                color: "#1d232e"; border.color: "#343b46"
                Text { anchors.centerIn: parent; text: "console"; color: "#9aa4b2"; font.pixelSize: 11 }
            }
            // rear bench (bottom)
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12 }
                height: parent.height * 0.13; radius: 8
                color: "#1d232e"; border.color: "#343b46"
                Text {
                    anchors.left: parent.left; anchors.leftMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: "rear bench / trunk ▾"
                    color: "#9aa4b2"; font.pixelSize: 11
                }
            }
            // listening position (driver seat, left-front)
            Rectangle {
                width: 76; height: 52; radius: 8
                x: parent.width * 0.24 - 38; y: parent.height * 0.52
                color: backend.selectedChannel === 0 ? "#2a4a63" : "#232830"
                border.color: "#7fb2d9"; border.width: 2
                Text { anchors.centerIn: parent; anchors.verticalCenterOffset: -8; text: "◉ LISTEN"; color: "#e8edf3"; font.pixelSize: 11; font.bold: true }
                Text { anchors.centerIn: parent; anchors.verticalCenterOffset: 10; text: "driver seat"; color: "#9aa4b2"; font.pixelSize: 11 }
            }
            Rectangle { // passenger seat
                width: 76; height: 52; radius: 8
                x: parent.width * 0.76 - 38; y: parent.height * 0.52
                color: "#232830"; border.color: "#343b46"
                Text { anchors.centerIn: parent; anchors.verticalCenterOffset: -8; text: "seat"; color: "#d7dce4"; font.pixelSize: 11; font.bold: true }
                Text { anchors.centerIn: parent; anchors.verticalCenterOffset: 10; text: "passenger"; color: "#9aa4b2"; font.pixelSize: 11 }
            }
            Label {
                anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter; margins: 4 }
                objectName: "taSchematicScaleNote"
                text: "schematic — not to scale"
                color: "#9aa4b2"; font.pixelSize: 11; font.bold: true
            }
            Repeater {
                model: parent.parent.spots
                delegate: Rectangle {
                    required property var modelData
                    objectName: "taSpeaker_" + root.chLabel(modelData.ch)
                    width: 72; height: 30; radius: 15
                    x: Math.max(4, Math.min(parent.width - 76, parent.width * modelData.x - 36))
                    y: Math.max(36, Math.min(parent.height - 52, parent.height * modelData.y - 15))
                    color: backend.selectedChannel === modelData.ch ? "#2a4a63" : "#20242c"
                    border.color: root.channelColors[modelData.ch]; border.width: backend.selectedChannel === modelData.ch ? 2 : 1
                    Text {
                        anchors.centerIn: parent
                        text: modelData.name
                        color: "#e8edf3"; font.pixelSize: 11; font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: backend.selectChannel(modelData.ch)
                    }
                }
            }
        }
    }

    // =========================================================================
    // Routing workspace: H1–H10 × 8 lanes (Rust-decoded)
    // =========================================================================
    component RoutingWorkspace: ColumnLayout {
        spacing: 6
        Label {
            Layout.leftMargin: 10; Layout.topMargin: 8; Layout.fillWidth: true
            objectName: "routingTitle"
            text: "Routing matrix — 8 lanes per output (r33 record; values 0x00/0x64 only are draft-editable; lane 0/2/4/6 = left-hypothesis, 1/3/5/7 = right-hypothesis — INFERRED parity, not verified, no Dolby claim). APPLY blocked — H2 (hardware write policy, not channel H2)."
            color: "#e8edf3"; font.pixelSize: 13; font.bold: true; wrapMode: Text.Wrap
        }
        Label {
            Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.fillWidth: true
            objectName: "routingMuteNote"
            text: "Channel mute/enable (channel strip & Tuning) is separate from these routing lanes: a muted channel can still show lanes ON here, and vice versa."
            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
            MouseArea { id: muteHover; anchors.fill: parent; hoverEnabled: true }
            ToolTip.visible: muteHover.containsMouse
            ToolTip.text: "Mute/enable is the per-channel enable byte (Tuning tab). Routing lanes are the r33 source matrix. They are independent dimensions — neither implies the other."
        }
        TippedText {
            Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.fillWidth: true
            objectName: "routingGlobalsNote"
            tipText: "Read-only power/globals: mode (G0) and master volume (G1) have UNKNOWN/unsupported semantics in Q1 — no routing-mode or volume writes exist. Hovering shows this note; the line itself stays readable."
            mainText: {
                var g = root.q1 ? root.q1.globals : null;
                if (!g) return "Globals: unknown (connect first). Routing/source mode is read-only (UNKNOWN semantics); no mode changes exist in Q1.";
                var g0 = g.g0 || {};
                var g1 = g.g1 || {};
                return "Mode/source (G0): " + (g0.mode_label || "UNKNOWN") + " · Master volume raw: " + (g1.master_volume_raw !== undefined ? g1.master_volume_raw : "unknown")
                       + " — globals are read-only in Q1 (reasons in tooltip)";
            }
            textColor: "#9aa4b2"; textSize: 11
        }
        Rectangle {
            Layout.fillWidth: true; Layout.fillHeight: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
            color: "#1c2027"; radius: 4
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 8
                spacing: 4
                // Q1-03c: EVERY lane header carries the same inferred-side
                // marker ("L0 L?" / "L1 R?" …) — stale odd-lane "?" reads fixed.
                GridLayout {
                    objectName: "routingHeaderGrid"
                    Layout.fillWidth: true
                    columns: 10
                    columnSpacing: 4
                    rowSpacing: 2
                    Label { text: "Output"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true }
                    Repeater {
                        model: ["L0 L?", "L1 R?", "L2 L?", "L3 R?", "L4 L?", "L5 R?", "L6 L?", "L7 R?", "Affected"]
                        delegate: Label {
                            objectName: "routingHeader_" + (modelData.indexOf(" ") > 0 ? modelData.substring(0, modelData.indexOf(" ")) : modelData)
                            text: modelData; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; horizontalAlignment: Text.AlignHCenter
                            Layout.preferredWidth: 78
                        }
                    }
                }
                Flickable {
                    id: routingFlick
                    objectName: "routingFlickable"
                    Layout.fillWidth: true; Layout.fillHeight: true
                    contentWidth: width - 18
                    contentHeight: routingCol.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AlwaysOn; width: 14 }
                    ColumnLayout {
                        id: routingCol
                        width: parent.width
                        spacing: 4
                    GridLayout {
                        id: routingGrid
                        Layout.fillWidth: true
                        columns: 10
                        columnSpacing: 4
                        rowSpacing: 3
                        Repeater {
                            model: 10
                            delegate: RowLayout {
                                required property int index
                                Layout.columnSpan: 10
                                spacing: 4
                                property var rowCh: root.draftChannels.length === 10 ? root.draftChannels[index] : root.channels[index]
                                property var routing: rowCh ? rowCh.routing : null
                                Button {
                                    text: root.chLabel(index)
                                    objectName: "routingRow_" + root.chLabel(index)
                                    Accessible.name: "Select " + root.chLabel(index) + " in routing matrix"
                                    highlighted: backend.selectedChannel === index
                                    Layout.preferredWidth: 76
                                    Layout.preferredHeight: 30
                                    onClicked: backend.selectChannel(index)
                                }
                                Repeater {
                                    model: routing && routing.lanes ? routing.lanes : []
                                    delegate: Button {
                                        id: laneBtn
                                        required property var modelData
                                        required property int index
                                        property int rowChIdx: parent.index !== undefined ? parent.index : -1
                                        // Q1-03c: editableInDraft mirrors
                                        // modelData.editable_in_draft for tests.
                                        property bool editableInDraft: !!(modelData && modelData.editable_in_draft)
                                        objectName: "routingCell_" + root.chLabel(rowChIdx) + "_" + index
                                        Accessible.name: "Channel " + root.chLabel(rowChIdx) + " lane " + index
                                                          + (modelData.on ? " ON, toggle" : modelData.off ? " OFF, toggle" : " read-only raw")
                                        Layout.preferredWidth: 78
                                        Layout.preferredHeight: 30
                                        enabled: root.hasDraft && modelData.editable_in_draft
                                        opacity: enabled ? 1.0 : 0.55
                                        text: (modelData.raw_hex || "?") + (modelData.on ? " ON" : modelData.off ? " OFF" : " raw")
                                        ToolTip.visible: hovered
                                        ToolTip.text: enabled
                                            ? "Click to toggle this lane in the draft (0x00 ↔ 0x64, draft only)."
                                            : "Read-only lane (outside {0x00,0x64} or no draft) — cannot toggle."
                                        background: Rectangle {
                                            radius: 3
                                            color: modelData.on ? "#1d4023" : (modelData.off ? "#21262f" : "#191d24")
                                            // Q1-03c: hover/focus border + dashed
                                            // affordance on OFF cells so they
                                            // read as clickable toggles, not
                                            // disabled fields; read-only raw
                                            // cells get a distinct muted style.
                                            border.color: !enabled ? "#2b313c"
                                                : (laneBtn.hovered || laneBtn.activeFocus) ? "#7fb2d9"
                                                : modelData.on ? "#4caf6d" : "#5b6b82"
                                            border.width: (laneBtn.hovered || laneBtn.activeFocus) && enabled ? 2 : 1
                                            Rectangle {
                                                visible: modelData.off && enabled
                                                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 2 }
                                                height: 2; radius: 1; color: "#7fb2d9"; opacity: 0.65
                                            }
                                        }
                                        contentItem: Label {
                                            text: laneBtn.text + (modelData.off && enabled ? "  ⤾" : "")
                                            color: modelData.on ? "#b9f2c6" : (enabled ? "#e8edf3" : "#8b95a5")
                                            font.pixelSize: 11; font.bold: modelData.on
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                        onClicked: {
                                            var cur = modelData.raw;
                                            var next = cur === 0x64 ? 0 : 100;
                                            backend.setRoutingLane(root.chLabel(rowChIdx), index, next, backend.q1Generation);
                                        }
                                    }
                                }
                                Label {
                                    text: routing ? ("active: " + (routing.active_lanes || []).length + " lane(s) · dirty: " + root.perChannelDirty(index)) : "unknown"
                                    color: "#9aa4b2"; font.pixelSize: 11; Layout.fillWidth: true; elide: Text.ElideRight
                                }
                            }
                        }
                    }
                    Label {
                        objectName: "routingNote"
                        text: "Click a toggle cell (hover/focus highlights it) to flip 0x00 ↔ 0x64 in the draft only. Greyed cells are read-only raw lanes; Rust refuses any row leaving the conservative set, never clamped. Undo/diff: Tuning tab."
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Label {
                        visible: !root.hasDraft
                        text: "Routing edits need a draft: connect (snapshot creates it). In REAL mode edits stay in draft; applied routing changes are blocked (H2)."
                        color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    }
                }
            }
        }
    }

    // =========================================================================
    // Time Alignment workspace: car schematic + Rust TA preview
    // =========================================================================
    component TimeAlignmentWorkspace: RowLayout {
        Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.topMargin: 6; Layout.bottomMargin: 8
        spacing: 8
        // Schematic panel
        Rectangle {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 380
            color: "#1c2027"; radius: 4
            clip: true
            objectName: "taSchematicPanel"
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 8
                spacing: 4
                Label {
                    objectName: "taSchematicTitle"
                    text: "Vehicle schematic (original) — speaker positions & listening position"
                    color: "#e8edf3"; font.pixelSize: 12; font.bold: true
                    wrapMode: Text.Wrap; Layout.fillWidth: true
                }
                Label {
                    objectName: "taSchematicNote"
                    text: "Positions are display schematics only; distances below are the physical inputs. Click a speaker to select its channel."
                    color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                }
                Item {
                    Layout.fillWidth: true; Layout.fillHeight: true
                    CarSchematic { anchors.fill: parent }
                }
            }
        }
        // Inputs + Rust preview panel
        Rectangle {
            Layout.preferredWidth: root.width >= 1500 ? 520 : 480
            Layout.fillHeight: true
            color: "#1c2027"; radius: 4
            clip: true
            objectName: "taPanel"
            Flickable {
                id: taFlick
                objectName: "taFlickable"
                anchors.fill: parent
                anchors.margins: 8
                // Q1-03d: contentWidth is NOT bound (a ColumnLayout child
                // auto-sizes it from implicitWidth, which stays at the
                // unwrapped single-line width). Instead taCol itself is
                // width-bound to the Flickable viewport minus the
                // always-on scrollbar lane, and its wrapping labels carry
                // Layout.minimumWidth: 0 — so subtitle/footnote text wraps
                // inside the panel instead of forcing a wider column.
                contentHeight: taCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AlwaysOn; width: 14
                    objectName: "taScrollBar"
                }
                ColumnLayout {
                    id: taCol
                    width: Math.max(0, taFlick.width - 18)
                    spacing: 5
                    Label {
                        objectName: "taTitle"
                        text: "Manual distance → Rust TA preview (proposal only)"
                        color: "#e8edf3"; font.pixelSize: 13; font.bold: true
                        wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                    }
                    Label {
                        objectName: "taUnitsNote"
                        text: "Physical distance (input) vs computed electronic delay (ms) vs INFERRED raw — separate. Negatives reported, never clamped."
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                    }
                    // Q1-03d: same stretch trap as the button row below —
                    // at >=1500 the row's implicit width was 520px in a
                    // 486px column (480/520 panel minus margins+lanelane),
                    // re-inflating every wrapping label above it. The row
                    // is now fillWidth/minWidth:0 and the >=1500 controls
                    // are sized to fit the column (fits at both sizes).
                    RowLayout {
                        Layout.fillWidth: true; Layout.minimumWidth: 0
                        spacing: 6
                        Label { text: "Unit:"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 30; elide: Text.ElideRight }
                        ComboBox {
                            id: taUnitCombo
                            objectName: "taUnitCombo"
                            Accessible.name: "Distance unit"
                            Layout.preferredWidth: root.width >= 1500 ? 88 : 84
                            Layout.maximumWidth: root.width >= 1500 ? 88 : 84
                            model: ["cm", "m", "mm", "in", "ft"]
                            currentIndex: 0
                            onActivated: root.taUnit = currentText
                        }
                        Label { text: "Ref:"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 28; elide: Text.ElideRight }
                        ComboBox {
                            id: taRefCombo
                            objectName: "taReferenceCombo"
                            Accessible.name: "Reference channel (auto-farthest when unset)"
                            Layout.preferredWidth: root.width >= 1500 ? 148 : 138
                            Layout.maximumWidth: root.width >= 1500 ? 148 : 138
                            model: ["(auto-farthest)"].concat(root.channelNames)
                            ToolTip.visible: hovered
                            ToolTip.text: "Reference channel. '(auto-farthest)' uses the farthest entered distance as reference."
                            onActivated: root.taReference = currentIndex === 0 ? "" : currentText
                        }
                        Label { text: "Temp:"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 40; elide: Text.ElideRight }
                        StepField {
                            id: taTempSpin
                            fieldName: "taTemperatureSpin"
                            accessibleLabel: "Temperature in degrees Celsius"
                            intValue: 20; minV: -20; maxV: 50; stepV: 1; scaleV: 1
                            fieldWidth: root.width >= 1500 ? 56 : 52
                            btnWidth: root.width >= 1500 ? 24 : 22
                            Layout.maximumWidth: root.width >= 1500 ? 124 : 112
                            onEdited: function(v) { root.taTemperature = v; }
                        }
                    }
                    GridLayout {
                        Layout.fillWidth: true
                        columns: 5
                        columnSpacing: 6
                        rowSpacing: 3
                        Label { text: "Channel"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true }
                        Label { text: "Distance"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true }
                        Label { text: "≈ delay (ms)*"; color: "#e8c96a"; font.pixelSize: 11; font.bold: true }
                        Label { text: "Current raw"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true }
                        Label { text: "Select"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true }
                        Repeater {
                            model: 10
                            delegate: Rectangle {
                                required property int index
                                Layout.columnSpan: 5
                                Layout.fillWidth: true
                                implicitHeight: 30
                                radius: 3
                                color: backend.selectedChannel === index ? "#2a3d52" : "transparent"
                                property var chRow: root.channels[index]
                                RowLayout {
                                    anchors.fill: parent
                                    spacing: 6
                                    Label {
                                        objectName: "taChannelLabel_" + root.chLabel(index)
                                        text: root.chLabel(index); color: root.channelColors[index]; font.pixelSize: 11; font.bold: true; Layout.preferredWidth: 40
                                    }
                                    StepField {
                                        fieldName: "taDistanceSpin_" + root.chLabel(index)
                                        accessibleLabel: "Distance to " + root.chLabel(index) + " in selected unit"
                                        intValue: root.taDistances[root.chLabel(index)] !== undefined ? root.taDistances[root.chLabel(index)] : 0
                                        minV: 0; maxV: 2000; stepV: 1; scaleV: 1
                                        fieldWidth: 80
                                        onEdited: function(v) { root.taDistances[root.chLabel(index)] = v; }
                                    }
                                    Label {
                                        property var dNow: root.taDistances[root.chLabel(index)]
                                        property real scaleM: root.taUnit === "m" ? 1 : root.taUnit === "cm" ? 0.01
                                                          : root.taUnit === "mm" ? 0.001 : root.taUnit === "in" ? 0.0254 : 0.3048
                                        objectName: "taDelayApprox_" + root.chLabel(index)
                                        text: dNow !== undefined && dNow > 0
                                              ? ((dNow * scaleM) / 343.0 * 1000).toFixed(2) + " ms"
                                              : "—"
                                        color: "#e8c96a"; font.pixelSize: 11; Layout.preferredWidth: 76
                                        elide: Text.ElideNone
                                    }
                                    Label {
                                        text: chRow && chRow.delay && chRow.delay.raw !== null && chRow.delay.raw !== undefined ? chRow.delay.raw : "unknown"
                                        color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 80
                                    }
                                    Button {
                                        text: "use"
                                        objectName: "taSelect_" + root.chLabel(index)
                                        Accessible.name: "Select channel " + root.chLabel(index)
                                        Layout.preferredWidth: 52; Layout.preferredHeight: 28
                                        highlighted: backend.selectedChannel === index
                                        onClicked: backend.selectChannel(index)
                                    }
                                }
                            }
                        }
                    }
                    Label {
                        objectName: "taDelayApproxNote"
                        text: "* ≈ delay (ms) is a display estimate distance/c (c≈343 m/s at 20 °C) relative to zero — the authoritative signed delay vs the reference comes from the Rust preview table below (Delay ms column). Raw encodings stay INFERRED (raw/48000)."
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                        // Q1-03d: no maxLineCount/elide — wraps fully.
                    }
                    // Q1-03d: this RowLayout's implicit width (~561px:
                    // calc button + opt-in checkbox + preview button)
                    // exceeded the 446px column at 1280 and — because a
                    // ColumnLayout stretches every row to its widest
                    // implicit width — inflated taTitle/taUnitsNote/the
                    // footnote to 561px, recreating the right-edge clip.
                    // Wrap it with Layout.fillWidth + minimumWidth: 0 so
                    // the row stays at the column width and its children
                    // shrink/wrap inside the panel instead.
                    RowLayout {
                        Layout.fillWidth: true; Layout.minimumWidth: 0
                        spacing: 8
                        Button {
                            text: "Calculate preview (Rust)"
                            objectName: "taCalculateButton"
                            Accessible.name: "Calculate time alignment preview in Rust"
                            enabled: backend.connected
                            onClicked: {
                                var rows = [];
                                for (var i = 0; i < 10; i++) {
                                    var d = root.taDistances[root.chLabel(i)];
                                    if (d !== undefined && d > 0)
                                        rows.push({ channel: root.chLabel(i), distance: d });
                                }
                                var args = { channels: rows, distance_unit: root.taUnit,
                                             temperature_c: root.taTemperature };
                                if (root.taReference) args.reference_channel = root.taReference;
                                root.q1Cmd("auto_ta_manual", args);
                            }
                        }
                        CheckBox {
                            objectName: "taProvisionalCheck"
                            Accessible.name: "Opt in to provisional raw encoding preview into draft"
                            text: "preview to draft needs provisional opt-in"
                            font.pixelSize: 11
                            Layout.minimumWidth: 0; Layout.fillWidth: true
                            checked: root.taProvisionalOptIn
                            onToggled: root.taProvisionalOptIn = checked
                        }
                        Button {
                            text: "Preview into draft"
                            objectName: "taPreviewButton"
                            Accessible.name: "Preview proposed delays into draft (provisional encoding)"
                            enabled: root.hasDraft && root.autoTaResult && root.autoTaResult.channels && root.taProvisionalOptIn
                            ToolTip.visible: hovered
                            ToolTip.text: "Writes draft delay raws only (INFERRED raw/48000). Requires the provisional opt-in."
                            onClicked: {
                                var rows = [];
                                var chans = root.autoTaResult.channels || [];
                                for (var i = 0; i < chans.length; i++)
                                    rows.push({ channel: chans[i].channel,
                                                proposed_electronic_delay_ms: chans[i].proposed_electronic_delay_ms,
                                                delay_ms: chans[i].proposed_electronic_delay_ms });
                                root.q1Cmd("auto_ta_preview_to_draft", { channels: rows, provisional: true });
                            }
                        }
                    }
                    Label {
                        objectName: "taResultSummary"
                        text: {
                            var r = root.autoTaResult;
                            if (!r) return "No TA proposal yet — enter distances and calculate. Fail-closed: missing snapshot/distances are refused by Rust, never guessed.";
                            if (r.error) return "TA refused: " + (r.error.code || "") + " — " + (r.error.message || "");
                            return "Proposal (reference " + (r.reference_channel || "?") + " · c="
                                   + (r.speed_of_sound_mps ? Number(r.speed_of_sound_mps).toFixed(1) : "?")
                                   + " m/s at " + (r.temperature_c !== undefined ? r.temperature_c : "?") + " °C) — proposal only, no hardware write.";
                        }
                        color: (root.autoTaResult && root.autoTaResult.error) ? "#f2b8b5" : "#7fb2d9"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                    }
                    // Q1-03d: same stretch trap — once populated, this
                    // 6-column preview grid's preferred widths summed to
                    // 520px and re-stretched the whole column (clipping
                    // taUnitsNote at the right edge again). Narrower
                    // preferred widths + fillWidth/minWidth:0 keep it
                    // inside the panel; values still fit ("110.0 cm").
                    GridLayout {
                        Layout.fillWidth: true; Layout.minimumWidth: 0
                        visible: root.autoTaResult && root.autoTaResult.channels
                        columns: 6
                        columnSpacing: 5
                        rowSpacing: 3
                        Repeater { model: ["Ch", "Distance", "Delay ms", "Arrival offset", "Raw (INFERRED)", "Policy valid"]
                            delegate: Label { text: modelData; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true } }
                        Repeater {
                            model: root.autoTaResult && root.autoTaResult.channels ? root.autoTaResult.channels : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.columnSpan: 6
                                spacing: 5
                                Label { text: modelData.channel; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 32 }
                                Label { text: modelData.input_distance !== undefined ? modelData.input_distance + " " + (modelData.input_distance_unit || root.taUnit) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 78 }
                                Label { text: modelData.proposed_electronic_delay_ms !== undefined ? Number(modelData.proposed_electronic_delay_ms).toFixed(3) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 72 }
                                Label { text: modelData.acoustic_arrival_offset_vs_reference_ms !== undefined ? Number(modelData.acoustic_arrival_offset_vs_reference_ms).toFixed(3) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 86 }
                                Label { text: modelData.selected_raw !== null && modelData.selected_raw !== undefined ? modelData.selected_raw : "—"; color: "#e8c96a"; font.pixelSize: 11; Layout.preferredWidth: 86 }
                                Label { text: modelData.apply_policy_valid ? "yes" : "no"; color: "#9aa4b2"; font.pixelSize: 11 }
                            }
                        }
                    }
                    Label {
                        objectName: "taWarnings"
                        visible: root.autoTaResult && root.autoTaResult.warnings
                        text: root.autoTaResult ? ("Warnings: " + (root.autoTaResult.warnings || []).join("  ·  ")) : ""
                        color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                    }
                    Rectangle {
                        Layout.fillWidth: true; implicitHeight: autoTaCol.implicitHeight + 12
                        color: "#20242c"; radius: 4
                        ColumnLayout {
                            id: autoTaCol
                            anchors.fill: parent; anchors.margins: 6
                            spacing: 4
                            Label { text: "Auto TA (acoustic) — DEMO fixture only in Q1 UI"; color: "#e8edf3"; font.pixelSize: 12; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0 }
                            Label {
                                objectName: "autoTaGateNote"
                                text: "Fail-closed without a validated common timebase (loopback calibration, common clock, reference validation). DEMO impulses are synthetic and labelled DEMO — not acoustic truth."
                                color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                            }
                            RowLayout {
                                spacing: 8
                                Button {
                                    text: "Run DEMO acoustic TA"
                                    objectName: "autoTaDemoButton"
                                    Accessible.name: "Run DEMO acoustic time alignment (synthetic impulses)"
                                    enabled: backend.connected
                                    onClicked: root.q1Cmd("auto_ta_acoustic", { demo: true, reference_channel: root.taReference || "H1" })
                                }
                                Label { text: "DEMO/SIMULATED data only — calibration gates/refusals are shown below."; color: "#ffd97a"; font.pixelSize: 11 }
                            }
                            Label {
                                objectName: "autoTaResultSummary"
                                visible: root.autoTaResult && root.autoTaResult.channels && root.autoTaResult.command === "auto_ta_acoustic"
                                text: root.autoTaResult ? ("Acoustic result: " + (root.autoTaResult.status || root.autoTaResult.command || "")
                                       + " — see table above; crossover group delay is NOT separated; relative-only, no absolute/SPL claim.")
                                       : ""
                                color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true; Layout.minimumWidth: 0
                            }
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // Presets / Backup workspace
    // =========================================================================
    component PresetsWorkspace: ColumnLayout {
        spacing: 6
        Label {
            Layout.leftMargin: 10; Layout.topMargin: 8; Layout.fillWidth: true
            objectName: "presetsTitle"
            text: "Presets / Backup — Qt store (separate from Tauri; load/import go to draft only, hardware restore blocked E_H2_NOT_REQUESTED)"
            color: "#e8edf3"; font.pixelSize: 13; font.bold: true; wrapMode: Text.Wrap
        }
        RowLayout {
            Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.fillWidth: true
            spacing: 6
            TextField {
                id: presetNameField
                objectName: "presetNameField"
                Accessible.name: "New preset display name"
                placeholderText: "Preset name (1–120 chars)"
                color: "#e8edf3"
                Layout.preferredWidth: 240
            }
            Button {
                text: "Save snapshot preset"
                objectName: "presetSaveButton"
                Accessible.name: "Save current device snapshot as a preset (backup truth)"
                enabled: backend.connected && presetNameField.text.trim() !== ""
                ToolTip.visible: hovered
                ToolTip.text: "Saves the connected source snapshot exactly as read (the backup truth). Use this for a device backup."
                onClicked: root.q1Cmd("preset_save", { name: presetNameField.text.trim() })
            }
            Button {
                text: "Save draft preset"
                objectName: "presetSaveDraftButton"
                Accessible.name: "Save current draft (with edits) as a preset"
                enabled: root.hasDraft && presetNameField.text.trim() !== ""
                ToolTip.visible: hovered
                ToolTip.text: "Saves the current draft including your tuning edits — not the device snapshot. Load sends it to draft only, never to hardware."
                onClicked: root.q1Cmd("preset_save", { name: presetNameField.text.trim(), include_draft: true })
            }
            Button {
                text: "Refresh list"
                objectName: "presetListButton"
                Accessible.name: "Refresh preset list"
                onClicked: root.q1Cmd("preset_list", {})
            }
            Item { Layout.fillWidth: true }
            Label {
                objectName: "presetActionLabel"
                text: root.lastPresetAction
                color: "#9aa4b2"; font.pixelSize: 11; elide: Text.ElideRight; Layout.maximumWidth: 420
            }
        }
        Label {
            Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.fillWidth: true
            objectName: "presetSaveHelpLabel"
            text: "Save snapshot = device data as read (backup). Save draft = your edits. Either way Load goes to draft only — hardware restore stays blocked (E_H2_NOT_REQUESTED). Click a row to select it; Rename uses the name field above. Compare checks a preset against the current snapshot (\"snapshot\" reserved ref; needs a connected snapshot) — preview only."
            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
        }
        Rectangle {
            Layout.fillWidth: true; Layout.fillHeight: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
            color: "#1c2027"; radius: 4
            ScrollView {
                anchors.fill: parent
                anchors.margins: 8
                contentWidth: availableWidth - 18
                ColumnLayout {
                    width: parent.width
                    spacing: 4
                    Label {
                        objectName: "presetListErrorLabel"
                        visible: root.presetListError !== ""
                        text: root.presetListError
                        color: "#f2b8b5"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Label {
                        visible: root.presetList.length === 0
                        text: "No presets listed — save one above (offline persistence), or the store is empty. Corrupt entries are listed as errors by Rust, never fatal."
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Repeater {
                        model: root.presetList
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            implicitHeight: 36
                            radius: 3
                            color: root.selectedPresetIndex === index ? "#2a3d52" : "transparent"
                            property string pid: modelData.preset_id || modelData.id || ""
                            RowLayout {
                                anchors.fill: parent
                                spacing: 6
                                Label {
                                    text: (modelData.name || pid) + "  ·  " + pid
                                          + (modelData.schema_version !== undefined ? "  ·  schema v" + modelData.schema_version : "")
                                          + (modelData.firmware ? "  ·  FW " + modelData.firmware : "")
                                          + (modelData.source ? "  ·  " + modelData.source : "")
                                    color: "#d7dce4"; font.pixelSize: 11; Layout.fillWidth: true; elide: Text.ElideRight
                                }
                                Button {
                                    text: "Load → draft"
                                    objectName: "presetLoad_" + index
                                    Accessible.name: "Load preset " + pid + " into draft (offline ok, never hardware)"
                                    enabled: pid !== ""
                                    Layout.preferredHeight: 30
                                    onClicked: { root.selectedPresetIndex = index; root.q1Cmd("preset_load", { preset_id: pid }); }
                                }
                                Button {
                                    text: "Rename"
                                    objectName: "presetRename_" + index
                                    Accessible.name: "Rename preset " + pid
                                    enabled: pid !== "" && presetNameField.text.trim() !== ""
                                    Layout.preferredHeight: 30
                                    onClicked: { root.selectedPresetIndex = index; root.q1Cmd("preset_rename", { preset_id: pid, new_name: presetNameField.text.trim() }); }
                                }
                                Button {
                                    text: "Compare"
                                    objectName: "presetCompare_" + index
                                    Accessible.name: "Compare preset " + pid + " with current snapshot (preview only)"
                                    enabled: pid !== "" && backend.connected
                                    Layout.preferredHeight: 30
                                    onClicked: {
                                        root.selectedPresetIndex = index;
                                        root.q1Cmd("preset_compare", { preset_id_a: pid, preset_id_b: "snapshot" });
                                    }
                                }
                                Button {
                                    text: "Export JSON"
                                    objectName: "presetExport_" + index
                                    Accessible.name: "Export preset " + pid + " as JSON file"
                                    enabled: pid !== ""
                                    Layout.preferredHeight: 30
                                    onClicked: {
                                        root.selectedPresetIndex = index;
                                        root.q1Cmd("preset_export", { preset_id: pid });
                                        // The reply arrives asynchronously; the save dialog
                                        // opens from onQ1CommandFinished handling below via
                                        // lastReply polling in the dialog opener.
                                        root.presetExportPending = pid;
                                    }
                                }
                                Button {
                                    text: "Delete"
                                    objectName: "presetDelete_" + index
                                    Accessible.name: "Delete preset " + pid
                                    enabled: pid !== ""
                                    Layout.preferredHeight: 30
                                    onClicked: { root.selectedPresetIndex = -1; root.q1Cmd("preset_delete", { preset_id: pid }); }
                                }
                                Button {
                                    text: "⛔ Restore to device"
                                    objectName: "presetRestoreBlocked_" + index
                                    Accessible.name: "Restore preset to device (blocked, H2 not requested)"
                                    // Q1-03c: visibly disabled look (dimmed +
                                    // muted border) — still clickable so the
                                    // Rust E_H2_NOT_REQUESTED probe answers.
                                    opacity: 0.45
                                    enabled: true
                                    Layout.preferredHeight: 30
                                    background: Rectangle {
                                        radius: 3; color: "#191d24"
                                        border.color: "#3a4049"; border.width: 1
                                    }
                                    contentItem: Label {
                                        text: "⛔ Restore to device"
                                        color: "#8b95a5"; font.pixelSize: 12
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                    ToolTip.visible: hovered
                                    ToolTip.text: "Blocked: hardware restore is disabled (E_H2_NOT_REQUESTED, H2 policy — not channel H2). Clicking shows the Rust refusal; Load → draft is the offline path."
                                    onClicked: backend.requestBlockedApply()
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                z: -1
                                onClicked: root.selectedPresetIndex = index
                            }
                        }
                    }
                    Connections {
                        target: root
                        function onLastReplyChanged() {
                            if (root.presetExportPending !== "" && root.lastReply
                                && root.lastReply.command === "preset_export" && root.lastReply.ok) {
                                var txt = JSON.stringify(root.lastReply.json ? (root.lastReply.json.preset || root.lastReply.json) : {}, null, 2);
                                root.presetExportPending = "";
                                root.presetExportJsonText = txt;
                                presetExportDialog.open();
                            }
                        }
                    }
                    RowLayout {
                        spacing: 6
                        Layout.fillWidth: true
                        Button {
                            text: "Compare selected vs snapshot"
                            objectName: "presetCompareButton"
                            Accessible.name: "Compare first listed preset with current snapshot (preview only)"
                            enabled: root.presetList.length > 0 && backend.connected
                            onClicked: {
                                var sel = root.selectedPresetIndex >= 0 ? root.selectedPresetIndex : 0;
                                var p = root.presetList[sel];
                                var pid2 = p ? (p.preset_id || p.id || "") : "";
                                if (pid2 !== "")
                                    root.q1Cmd("preset_compare", { preset_id_a: pid2, preset_id_b: "snapshot" });
                            }
                        }
                        Button {
                            text: "Import JSON file…"
                            objectName: "presetImportButton"
                            Accessible.name: "Import preset JSON file into the Qt store"
                            onClicked: presetImportDialog.open()
                        }
                        Button {
                            text: "Export H1 backup JSON…"
                            objectName: "h1BackupExportButton"
                            Accessible.name: "Export full read-only H1 snapshot (raw hex, hashes, decoded) as JSON"
                            enabled: backend.connected
                            onClicked: root.q1Cmd("export_h1", {})
                        }
                        Item { Layout.fillWidth: true }
                    }
                    Label {
                        objectName: "presetCompareLabel"
                        visible: root.presetCompareDoc !== null
                        text: {
                            var c = root.presetCompareDoc;
                            if (!c) return "";
                            if (!c.ok)
                                return "Compare failed: " + ((c.error && c.error.code) || "?")
                                       + " — " + ((c.error && c.error.message) || "see error banner");
                            var changed = [];
                            var chans = c.channels || [];
                            for (var i = 0; i < chans.length; i++)
                                if (!chans[i].equal)
                                    changed.push(chans[i].channel + " (" + (chans[i].changed_fields || []).join(", ") + ")");
                            return "Compare " + (c.preset_id_a || "?") + " [" + (c.reference_a || "preset") + "] vs "
                                   + (c.preset_id_b || "?") + " [" + (c.reference_b || "preset") + "]: bank04 "
                                   + (c.bank04_equal ? "equal" : "DIFFERENT") + " · globals "
                                   + (c.globals_equal ? "equal" : "DIFFERENT")
                                   + (changed.length ? " · changed: " + changed.join("; ") : " · no per-channel changes")
                                   + " · preview only, no hardware write.";
                        }
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Label {
                        objectName: "h1ExportStatusLabel"
                        text: {
                            var h = root.h1ExportDoc;
                            if (!h) return "H1 backup: not exported yet in this session. Export is read-only; disconnected exports are explicit invalid documents (no synthesised hex).";
                            return "H1 export status: " + (h.status || "unknown") + " · complete=" + (h.complete ? "yes" : "no")
                                   + " · blocks=" + (h.blocks ? h.blocks.length : 0)
                                   + (h.status === "complete" ? " — full backup content lives in preset records saved from this snapshot."
                                                              : " — partial/invalid: missing data stays explicit, never synthesised.");
                        }
                        color: "#7fb2d9"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    RowLayout {
                        spacing: 6
                        Button {
                            text: "Save H1 export JSON… (to file)"
                            objectName: "h1ExportSaveButton"
                            Accessible.name: "Save last H1 export document to a chosen JSON file"
                            enabled: root.h1ExportDoc !== null
                            onClicked: h1ExportDialog.open()
                        }
                        Label {
                            text: '"Export H1 backup JSON…" above fetches the document; "Save H1 export JSON… (to file)" writes it to a chosen file. (Diagnostics also has an entry point.)'
                            color: "#9aa4b2"; font.pixelSize: 11; Layout.fillWidth: true; wrapMode: Text.Wrap
                        }
                    }
                    TextArea {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 130
                        readOnly: true; selectByMouse: true
                        objectName: "h1ExportPreview"
                        visible: root.h1ExportDoc !== null
                        text: root.h1ExportDoc ? JSON.stringify(root.h1ExportDoc, null, 2).substring(0, 4000) + "\n… (full document saved via dialog)" : ""
                        font.family: "monospace"; font.pixelSize: 11; color: "#aeb7c4"
                        background: Rectangle { color: "#171a1f"; radius: 3 }
                    }
                }
            }
        }
        FileDialog {
            id: presetExportDialog
            objectName: "presetExportDialog"
            fileMode: FileDialog.SaveFile
            nameFilters: ["JSON files (*.json)"]
            onAccepted: {
                var okSave = backend.saveTextToFile(String(selectedFile).replace(/^file:\/\//, ""), root.presetExportJsonText);
                root.lastPresetAction = okSave ? "Preset export JSON saved." : "Preset export save FAILED (path unwritable).";
            }
        }
        FileDialog {
            id: h1ExportDialog
            objectName: "h1ExportDialog"
            fileMode: FileDialog.SaveFile
            nameFilters: ["JSON files (*.json)"]
            onAccepted: {
                var txt = JSON.stringify(root.h1ExportDoc || {}, null, 2);
                var okSave = backend.saveTextToFile(String(selectedFile).replace(/^file:\/\//, ""), txt);
                root.lastPresetAction = okSave ? "H1 export JSON saved." : "H1 export save FAILED (path unwritable).";
            }
        }
        FileDialog {
            id: presetImportDialog
            objectName: "presetImportDialog"
            fileMode: FileDialog.OpenFile
            nameFilters: ["JSON files (*.json)"]
            onAccepted: {
                var path = String(selectedFile).replace(/^file:\/\//, "");
                var content = backend.readTextFile(path);
                if (content === "") {
                    root.lastPresetAction = "Preset import FAILED: file unreadable or empty.";
                    return;
                }
                root.q1Cmd("preset_import", { content: content });
            }
        }
    }

    // =========================================================================
    // Measurement / Auto EQ workspace
    // =========================================================================
    component MeasurementWorkspace: ColumnLayout {
        spacing: 6
        Label {
            Layout.leftMargin: 10; Layout.topMargin: 8; Layout.fillWidth: true
            objectName: "measurementTitle"
            text: "Measurement / Auto EQ / Auto TA — proposal-only analysis (predicted ≠ re-measured; live capture/playback NOT_IMPLEMENTED)"
            color: "#e8edf3"; font.pixelSize: 13; font.bold: true; wrapMode: Text.Wrap
        }
        RowLayout {
            Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.fillWidth: true
            spacing: 6
            Button {
                text: "Load DEMO measurement"
                objectName: "measurementDemoButton"
                Accessible.name: "Load built-in DEMO synthetic measurement (labelled, not a capture)"
                // Q1-12: single outstanding request only — issuing
                // measurement_list immediately would supersede the demo
                // import (its reply is dropped). The onQ1CommandFinished
                // handler refreshes the list after a successful import.
                onClicked: root.q1Cmd("measurement_demo", {});
            }
            Button {
                text: "Import CSV file…"
                objectName: "measurementImportButton"
                Accessible.name: "Import a CSV frequency-response measurement file"
                onClicked: measurementImportDialog.open()
            }
            Button {
                text: "Refresh list"
                objectName: "measurementListButton"
                Accessible.name: "Refresh measurement library"
                onClicked: root.q1Cmd("measurement_list", {})
            }
            Button {
                text: "Live capture ⛔ NOT_IMPLEMENTED"
                objectName: "liveCaptureBlockedButton"
                Accessible.name: "Live capture and playback are not implemented (disabled)"
                enabled: false
                opacity: 0.45
                background: Rectangle { color: "#191d24"; border.color: "#2b313c"; radius: 3 }
                contentItem: Label {
                    text: "Live capture ⛔ NOT_IMPLEMENTED"
                    color: "#77808e"; font.pixelSize: 12; font.bold: true
                    horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                }
                ToolTip.visible: hovered
                ToolTip.text: "NOT_IMPLEMENTED: no capture/playback adapter exists; the bridge never auto-plays on real speakers. Import/offline analysis only."
            }
            Label {
                text: "Live capture disabled — NOT_IMPLEMENTED"
                color: "#9aa4b2"; font.pixelSize: 11; font.italic: true
            }
            Item { Layout.fillWidth: true }
            Label {
                objectName: "measurementErrorLabel"
                text: root.measurementListError
                color: "#f2b8b5"; font.pixelSize: 11
            }
        }
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
            spacing: 8
            // Library + preview plot
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumWidth: 380
                color: "#1c2027"; radius: 4
                objectName: "measurementPanel"
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 4
                    Label { text: "Measurement library (measured data, distinct from modelled traces)"; color: "#e8edf3"; font.pixelSize: 12; font.bold: true }
                    Label {
                        objectName: "measurementMetaLabel"
                        text: {
                            var m = root.measurementPreview;
                            if (!m) return "Preview: load DEMO or import a CSV, then Preview. Uncalibrated (SPL never claimed).";
                            return "id " + (m.measurement_id || "?") + " · kind " + (m.kind || "?")
                                   + " · measured=" + (m.measured ? "yes" : "no") + " modeled=" + (m.modeled ? "yes" : "no")
                                   + " · Fs " + (m.sample_rate_hz || "?")
                                   + " · points " + (m.returned_points || 0) + "/" + (m.total_points || 0)
                                   + (m.spl_calibrated === false ? " · SPL uncalibrated" : "");
                        }
                        color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Repeater {
                        model: root.measurementList
                        delegate: RowLayout {
                            required property var modelData
                            required property int index
                            spacing: 6
                            Layout.fillWidth: true
                            Label {
                                text: (modelData.measurement_id || "?") + " · " + (modelData.kind || "?")
                                      + (modelData.source ? " · " + modelData.source : "")
                                      + (modelData.points !== undefined ? " · " + modelData.points + " pts" : "")
                                color: "#d7dce4"; font.pixelSize: 11; Layout.fillWidth: true; elide: Text.ElideRight
                            }
                            Button {
                                text: "Preview"
                                objectName: "measurementPreview_" + index
                                Accessible.name: "Preview measurement " + (modelData.measurement_id || "")
                                enabled: modelData.measurement_id !== undefined && modelData.measurement_id !== ""
                                onClicked: root.q1Cmd("measurement_preview", { measurement_id: modelData.measurement_id, max_points: 256 })
                            }
                            Button {
                                text: "Delete"
                                objectName: "measurementDelete_" + index
                                Accessible.name: "Delete measurement " + (modelData.measurement_id || "")
                                enabled: modelData.measurement_id !== undefined && modelData.measurement_id !== ""
                                // Q1-12: list refresh happens in the
                                // onQ1CommandFinished handler after the
                                // delete completes (single outstanding).
                                onClicked: root.q1Cmd("measurement_delete", { measurement_id: modelData.measurement_id });
                            }
                        }
                    }
                    Canvas {
                        id: measCanvas
                        objectName: "measurementCanvas"
                        // Q1-03c axis-geometry hooks for QtTest (kept in sync
                        // with the paint code below): plot bounds + last
                        // freq-tick label extent.
                        property real plotLeft: 52
                        property real plotRight: 0
                        property real plotBottom: 0
                        property real axisLabelRight: 0
                        property real axisLabelBottom: 0
                        Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumHeight: 160
                        onPaint: {
                            var ctx = getContext("2d");
                            ctx.resetTransform();
                            ctx.fillStyle = "#14171c"; ctx.fillRect(0, 0, width, height);
                            var mp = root.measurementPreview;
                            var pts = (mp && mp.points) ? mp.points : [];
                            // Q1-03c: explicit plot box with bottom room for
                            // freq tick labels + "Hz" axis caption and right
                            // room so the 20k label is never clipped.
                            var mgL = 52, mgR = 30, mgT = 40, mgB = 34;
                            var pw = Math.max(10, width - mgL - mgR);
                            var ph = Math.max(10, height - mgT - mgB);
                            var pvCenter = mgT + ph / 2;
                            var pvScale = ph / 30; // ±15 dB across plot height
                            measCanvas.plotLeft = mgL;
                            measCanvas.plotRight = mgL + pw;
                            measCanvas.plotBottom = mgT + ph;
                            measCanvas.axisLabelRight = 0;
                            measCanvas.axisLabelBottom = 0;
                            function xOfM(f) { return mgL + pw * (Math.log(Math.max(20, Math.min(20000, f)) / 20) / Math.log(1000)); }
                            function yOfM(db) { return Math.max(mgT, Math.min(mgT + ph, pvCenter - db * pvScale)); }
                            ctx.strokeStyle = "#2b313c"; ctx.fillStyle = "#8b95a5";
                            ctx.font = "11px sans-serif"; ctx.textAlign = "right";
                            for (var d = -12; d <= 12; d += 6) {
                                var yy = pvCenter - d * pvScale;
                                ctx.beginPath(); ctx.moveTo(mgL, yy); ctx.lineTo(mgL + pw, yy); ctx.stroke();
                                ctx.fillText(d, mgL - 6, yy + 3);
                            }
                            ctx.fillText("dB", mgL - 6, mgT - 4);
                            // Frequency axis: ticks + labels (Hz units) — was missing.
                            ctx.strokeStyle = "#2b313c";
                            ctx.textAlign = "center";
                            var fmarks = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
                            for (var fm = 0; fm < fmarks.length; fm++) {
                                var fx = xOfM(fmarks[fm]);
                                ctx.beginPath(); ctx.moveTo(fx, mgT); ctx.lineTo(fx, mgT + ph); ctx.stroke();
                                var flab = fmarks[fm] >= 1000 ? (fmarks[fm] / 1000) + "k" : ("" + fmarks[fm]);
                                var flx = Math.max(mgL + 14, Math.min(mgL + pw - 14, fx));
                                ctx.fillText(flab, flx, mgT + ph + 15);
                                measCanvas.axisLabelRight = Math.max(measCanvas.axisLabelRight, flx + 14);
                                measCanvas.axisLabelBottom = Math.max(measCanvas.axisLabelBottom, mgT + ph + 15);
                            }
                            ctx.fillText("Hz (log scale)", mgL + pw / 2, height - 4);
                            measCanvas.axisLabelBottom = Math.max(measCanvas.axisLabelBottom, height - 4);
                            if (pts.length < 2) {
                                ctx.fillStyle = "#9aa4b2"; ctx.font = "12px sans-serif"; ctx.textAlign = "center";
                                ctx.fillText("No measured points — load DEMO or import CSV (empty state is honest, never fabricated)", width / 2, height / 2);
                                return;
                            }
                            ctx.strokeStyle = "#ffd97a"; ctx.lineWidth = 2;
                            ctx.beginPath();
                            for (var i = 0; i < pts.length; i++) {
                                var f = pts[i].frequency_hz !== undefined ? pts[i].frequency_hz : (i + 1) * 100;
                                var dbv = pts[i].magnitude_db !== undefined ? pts[i].magnitude_db : pts[i];
                                var x = xOfM(f);
                                var y = yOfM(dbv);
                                if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
                            }
                            ctx.stroke();
                            var prop = root.autoEqProposal;
                            var pred = (prop && prop.predicted_curve) ? prop.predicted_curve : null;
                            var hasEst = !!(pred && pred.grid_hz && pred.proposed_db
                                            && pred.grid_hz.length === pred.proposed_db.length
                                            && pred.grid_hz.length >= 2);
                            if (hasEst) {
                                // Q1-03c: vivid cyan, thicker + longer dashes so
                                // the estimated-after trace clears the pale
                                // yellow measured trace visually.
                                ctx.strokeStyle = "#4dd0e1"; ctx.lineWidth = 2.5;
                                ctx.setLineDash([8, 3]);
                                ctx.beginPath();
                                for (var e = 0; e < pred.grid_hz.length; e++) {
                                    var ef = pred.grid_hz[e];
                                    var edb = pred.proposed_db[e];
                                    var ex = xOfM(ef);
                                    var ey = yOfM(edb);
                                    if (e === 0) ctx.moveTo(ex, ey); else ctx.lineTo(ex, ey);
                                }
                                ctx.stroke();
                                ctx.setLineDash([]);
                            }
                            ctx.fillStyle = "#ffd97a"; ctx.textAlign = "left"; ctx.font = "bold 11px sans-serif";
                            // Legend row with line swatches (measured solid
                            // yellow vs estimated dashed cyan).
                            ctx.strokeStyle = "#ffd97a"; ctx.lineWidth = 2; ctx.setLineDash([]);
                            ctx.beginPath(); ctx.moveTo(56, 12); ctx.lineTo(76, 12); ctx.stroke();
                            ctx.fillText("MEASURED (import) — not modeled", 80, 16);
                            if (hasEst) {
                                ctx.fillStyle = "#4dd0e1";
                                ctx.strokeStyle = "#4dd0e1"; ctx.lineWidth = 2.5; ctx.setLineDash([8, 3]);
                                ctx.beginPath(); ctx.moveTo(56, 28); ctx.lineTo(76, 28); ctx.stroke();
                                ctx.setLineDash([]);
                                ctx.fillText("- - estimated after (modelled, NOT re-measured)", 80, 32);
                            }
                        }
                        Component.onCompleted: requestPaint()
                        Connections {
                            target: root
                            function onMeasurementPreviewChanged() { measCanvas.requestPaint(); }
                            function onAutoEqProposalChanged() { measCanvas.requestPaint(); }
                        }
                        onWidthChanged: requestPaint()
                        onHeightChanged: requestPaint()
                    }
                }
            }
            // Auto EQ panel
            Rectangle {
                // Q1-03c: responsive width — at 1280 the left library panel
                // shrinks (see measurement panel) so this 4-column grid +
                // the "Cuts only" checkbox fit without right-edge clipping.
                // Q1-03d: 470px panel minus ScrollView 8px margins + its
                // always-on 14px scrollbar lane leaves ~436px of content
                // (contentWidth must subtract the lane too, else the
                // right column renders under the scrollbar). The 4 fields
                // first were 68+24+24+2=118px each (472+spacing > 436)
                // and the Cuts checkbox carried "Cuts only" (~85px at
                // font 12) in a 110px cap — both clipped. Fields are now
                // 56–60px/20–22px (≈102px each) and the visible label is
                // the shorter "Cuts" (full wording in tooltip/accessible
                // name), so the whole grid fits inside the panel.
                Layout.preferredWidth: root.width >= 1500 ? 500 : 470; Layout.fillHeight: true
                color: "#1c2027"; radius: 4
                objectName: "autoEqPanel"
                ScrollView {
                    anchors.fill: parent
                    anchors.margins: 8
                    contentWidth: availableWidth - 18
                    ScrollBar.vertical: ScrollBar {
                        policy: ScrollBar.AlwaysOn; width: 14
                        objectName: "autoEqScrollBar"
                    }
                    ColumnLayout {
                        width: parent.width
                        spacing: 6
                        Label { text: "Auto EQ (Rust optimizer, proposal only)"; color: "#e8edf3"; font.pixelSize: 13; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: 4
                            columnSpacing: 4
                            rowSpacing: 4
                            Label { text: "Target (dB)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            Label { text: "Max boost (dB)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            Label { text: "Max cut (dB)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            Label { text: "Cuts"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            StepField {
                                id: aeTargetSpin
                                fieldName: "autoEqTargetSpin"
                                accessibleLabel: "Auto EQ target level in decibels (one decimal)"
                                intValue: 0; minV: -120; maxV: 120; stepV: 5; scaleV: 10
                                fieldWidth: 60; btnWidth: 22
                                onEdited: function(v) { }
                            }
                            StepField {
                                id: aeBoostSpin
                                fieldName: "autoEqMaxBoostSpin"
                                accessibleLabel: "Auto EQ maximum boost in decibels (one decimal)"
                                intValue: 60; minV: 0; maxV: 120; stepV: 5; scaleV: 10
                                fieldWidth: 60; btnWidth: 22
                                onEdited: function(v) { }
                            }
                            StepField {
                                id: aeCutSpin
                                fieldName: "autoEqMaxCutSpin"
                                accessibleLabel: "Auto EQ maximum cut in decibels (one decimal)"
                                intValue: 120; minV: 0; maxV: 240; stepV: 5; scaleV: 10
                                fieldWidth: 60; btnWidth: 22
                                onEdited: function(v) { }
                            }
                            CheckBox {
                                id: aeCutsOnly
                                objectName: "autoEqCutsOnlyCheck"
                                Accessible.name: "Auto EQ cuts only (no boost)"
                                text: "Cuts"
                                font.pixelSize: 11
                                Layout.preferredHeight: 28
                                Layout.alignment: Qt.AlignVCenter
                                Layout.maximumWidth: 110
                                ToolTip.visible: hovered
                                ToolTip.text: "Cuts only: proposal may only cut (no boost). Unchecked allows boost up to Max boost."
                            }
                            Label { text: "Low freq (Hz)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            Label { text: "High freq (Hz)"; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                            Label { text: "range"; color: "#9aa4b2"; font.pixelSize: 11 }
                            Label { text: "20 Hz–20 kHz"; color: "#9aa4b2"; font.pixelSize: 11 }
                            StepField {
                                id: aeMinSpin
                                fieldName: "autoEqMinFreqSpin"
                                accessibleLabel: "Auto EQ minimum frequency in hertz"
                                intValue: 20; minV: 20; maxV: 20000; stepV: 10; scaleV: 1
                                fieldWidth: 56; btnWidth: 22
                                onEdited: function(v) { }
                            }
                            StepField {
                                id: aeMaxSpin
                                fieldName: "autoEqMaxFreqSpin"
                                accessibleLabel: "Auto EQ maximum frequency in hertz"
                                intValue: 20000; minV: 20; maxV: 20000; stepV: 10; scaleV: 1
                                fieldWidth: 56; btnWidth: 22
                                onEdited: function(v) { }
                            }
                            Label { text: ""; font.pixelSize: 11 }
                            Label { text: ""; font.pixelSize: 11 }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Button {
                                text: "Propose (DEMO)"
                                objectName: "autoEqProposeDemoButton"
                                Accessible.name: "Run Auto EQ proposal on DEMO measurement"
                                enabled: backend.connected && backend.selectedChannel >= 0
                                onClicked: root.q1Cmd("auto_eq_propose", {
                                                          channel: root.chLabel(backend.selectedChannel),
                                                          demo: true,
                                                          target_db: aeTargetSpin.intValue / 10.0,
                                                          freq_min_hz: aeMinSpin.intValue,
                                                          freq_max_hz: aeMaxSpin.intValue,
                                                          max_boost_db: aeBoostSpin.intValue / 10.0,
                                                          max_cut_db: aeCutSpin.intValue / 10.0,
                                                          cuts_only: aeCutsOnly.checked })
                            }
                            Button {
                                text: "Propose (selected)"
                                objectName: "autoEqProposeButton"
                                Accessible.name: "Run Auto EQ proposal on the selected measurement"
                                enabled: backend.connected && backend.selectedChannel >= 0
                                         && root.measurementPreview && root.measurementPreview.measurement_id
                                onClicked: root.q1Cmd("auto_eq_propose", {
                                                          channel: root.chLabel(backend.selectedChannel),
                                                          measurement_id: root.measurementPreview.measurement_id,
                                                          target_db: aeTargetSpin.intValue / 10.0,
                                                          freq_min_hz: aeMinSpin.intValue,
                                                          freq_max_hz: aeMaxSpin.intValue,
                                                          max_boost_db: aeBoostSpin.intValue / 10.0,
                                                          max_cut_db: aeCutSpin.intValue / 10.0,
                                                          cuts_only: aeCutsOnly.checked })
                            }
                            Button {
                                text: "Preview into draft"
                                objectName: "autoEqPreviewButton"
                                Accessible.name: "Preview Auto EQ proposal into draft (undo available)"
                                enabled: root.hasDraft && root.autoEqProposal && root.autoEqProposal.bands
                                ToolTip.visible: hovered
                                ToolTip.text: "Writes proposed bands into draft slots 0..n−1 (Rust-validated). Undo restores."
                                onClicked: {
                                    var bands = [];
                                    var pb = root.autoEqProposal.bands || [];
                                    for (var i = 0; i < pb.length; i++)
                                        bands.push({ frequency_hz: pb[i].frequency_hz, gain_db: pb[i].gain_db,
                                                     bandwidth_octaves: pb[i].bandwidth_octaves });
                                    root.q1Cmd("auto_eq_preview_to_draft", {
                                                   channel: root.chLabel(backend.selectedChannel), bands: bands });
                                }
                            }
                        }
                        Label {
                            objectName: "autoEqNote"
                            text: "Estimated after-curve only — never re-measured. Deep nulls not filled."
                            color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                            // Q1-03d: no max line count + no elide — the
                            // note wraps fully inside the panel width.
                        }
                        Label {
                            objectName: "autoEqSummary"
                            text: {
                                var p = root.autoEqProposal;
                                if (!p) return "No Auto EQ proposal yet. Missing snapshot/measurement fails closed (Rust refusal shown in the error banner).";
                                if (p.error) return "Auto EQ refused: " + (p.error.code || "") + " — " + (p.error.message || "");
                                var m = p.metrics || {};
                                var extra = "";
                                if (m.baseline_weighted_rms_error_db !== undefined)
                                    extra = " · RMS error before " + Number(m.baseline_weighted_rms_error_db).toFixed(2)
                                          + " dB → after (est) " + Number(m.proposed_weighted_rms_error_db || 0).toFixed(2) + " dB";
                                // Q1-03c: humanize the raw code in-line; the
                                // exact Rust code stays in the tooltip below.
                                var conf = (p.confidence !== undefined && p.confidence !== null) ? ("" + p.confidence) : "?";
                                var confHuman = conf === "uncertainty_not_supplied" ? "not supplied" : conf;
                                return "status " + (p.status || "?") + " · proposal_only=" + (p.proposal_only ? "yes" : "no")
                                       + " · bands " + ((p.bands || []).length)
                                       + " · DEMO " + (p.demo_label ? "yes" : "no")
                                       + " · confidence: " + confHuman + extra;
                            }
                            color: (root.autoEqProposal && root.autoEqProposal.error) ? "#f2b8b5" : "#7fb2d9"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                            MouseArea { id: confHover; anchors.fill: parent; hoverEnabled: true }
                            ToolTip.visible: confHover.containsMouse
                            ToolTip.text: root.autoEqProposal && root.autoEqProposal.confidence !== undefined
                                          ? ("Raw Rust confidence code: " + root.autoEqProposal.confidence) : ""
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            visible: root.autoEqProposal && root.autoEqProposal.bands
                            columns: 5
                            columnSpacing: 6
                            rowSpacing: 3
                            Repeater { model: ["Slot", "Freq Hz", "Gain dB", "BW oct", "Q"]
                            delegate: Label { text: modelData; color: "#9aa4b2"; font.pixelSize: 11; font.bold: true } }
                            Repeater {
                                model: root.autoEqProposal && root.autoEqProposal.bands ? root.autoEqProposal.bands : []
                                delegate: RowLayout {
                                    required property var modelData
                                    Layout.columnSpan: 5
                                    spacing: 6
                                    Label { text: modelData.proposed_slot !== undefined ? modelData.proposed_slot : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 50 }
                                    Label { text: modelData.frequency_hz !== undefined ? Math.round(modelData.frequency_hz) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 100 }
                                    Label { text: modelData.gain_db !== undefined ? Number(modelData.gain_db).toFixed(1) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 90 }
                                    Label { text: modelData.bandwidth_octaves !== undefined ? Number(modelData.bandwidth_octaves).toFixed(2) : "—"; color: "#d7dce4"; font.pixelSize: 11; Layout.preferredWidth: 90 }
                                    Label { text: modelData.q_derived !== undefined ? Number(modelData.q_derived).toFixed(2) : "—"; color: "#d7dce4"; font.pixelSize: 11 }
                                }
                            }
                        }
                        Label {
                            objectName: "autoEqWarnings"
                            visible: root.autoEqProposal && (root.autoEqProposal.residual_issues || root.autoEqProposal.warnings)
                            text: root.autoEqProposal ? ("Issues: " + JSON.stringify(root.autoEqProposal.residual_issues || root.autoEqProposal.warnings || [])) : ""
                            color: "#e8c96a"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                        }
                        Label {
                            text: "Auto TA: Time Alignment tab (manual + DEMO acoustic, fail-closed). No automatic apply."
                            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap; Layout.fillWidth: true
                        }
                    }
                }
            }
        }
        FileDialog {
            id: measurementImportDialog
            objectName: "measurementImportDialog"
            fileMode: FileDialog.OpenFile
            nameFilters: ["CSV measurements (*.csv)"]
            onAccepted: {
                var path = String(selectedFile).replace(/^file:\/\//, "");
                var content = backend.readTextFile(path);
                if (content === "") {
                    root.measurementListError = "E_MEASUREMENT_IMPORT: file unreadable or empty.";
                    return;
                }
                root.q1Cmd("measurement_import_csv", { content: content });
            }
        }
    }

    component DiagLabel: RowLayout {
                required property string k
                required property string v
                spacing: 5
                Layout.preferredWidth: 400
                Label { text: k + ":"; color: "#9aa4b2"; font.pixelSize: 11; Layout.preferredWidth: 120 }
                Label {
                    text: v; color: "#d7dce4"; font.pixelSize: 11
                    wrapMode: Text.Wrap; Layout.fillWidth: true
                    objectName: "diag_" + k.replace(/[\s:/]/g, "_")
                }
    }

    // =========================================================================
    // Diagnostics workspace
    // =========================================================================
    component DiagnosticsWorkspace: ColumnLayout {
        spacing: 6
        Rectangle {
            Layout.fillWidth: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.topMargin: 6
            implicitHeight: diagGrid2.implicitHeight + 16
            color: "#1c2027"; radius: 4
            GridLayout {
                id: diagGrid2
                anchors.fill: parent
                anchors.margins: 8
                columns: 4
                columnSpacing: 14
                rowSpacing: 4
                DiagLabel { k: "Connection state"; v: backend.connectionState }
                DiagLabel { k: "Mode"; v: (backend.mode || "none") + (backend.simulated ? " (simulator)" : "") + (backend.demoSourceLabel !== "" ? " (DEMO label)" : "") }
                DiagLabel { k: "VID:PID"; v: backend.vidPid !== "" ? backend.vidPid : "unknown" }
                DiagLabel { k: "Serial"; v: backend.serial !== "" ? backend.serial : "unknown" }
                DiagLabel { k: "Transport"; v: backend.transport !== "" ? backend.transport : "unknown" }
                DiagLabel { k: "Firmware"; v: backend.firmware !== "" ? backend.firmware : "unknown" }
                DiagLabel { k: "Read-only"; v: backend.readOnly ? "true" : "false" }
                DiagLabel { k: "Session"; v: backend.connected ? "connected + queried (ready)" : backend.connectionState }
                DiagLabel { k: "Source"; v: backend.source !== "" ? backend.source : "unknown" }
                DiagLabel { k: "Updated"; v: backend.lastUpdated !== "" ? backend.lastUpdated : "—" }
                DiagLabel { k: "Snapshot gen"; v: "" + backend.snapshotGeneration }
                DiagLabel { k: "Q1 gen"; v: "" + backend.q1Generation }
                DiagLabel { k: "Draft"; v: backend.draftPresent ? ("present (origin " + backend.draftOrigin + ", dirty " + backend.dirtyCount + ")") : "absent" }
                DiagLabel { k: "Undo/redo"; v: backend.undoDepth + " / " + backend.redoDepth }
                DiagLabel { k: "Last Q1 error"; v: backend.lastErrorCode !== "" ? backend.lastErrorCode : "none" }
                DiagLabel { k: "Error"; v: backend.connectionError !== "" ? backend.connectionError : "none" }
            }
        }
        RowLayout {
            Layout.leftMargin: 8; Layout.rightMargin: 8
            spacing: 6
            Button {
                text: "Refresh diagnostics"
                objectName: "refreshDiagnosticsButton"
                Accessible.name: "Refresh diagnostics"
                enabled: !backend.busy
                onClicked: backend.requestDiagnostics()
            }
            Button {
                text: "Refresh snapshot"
                objectName: "refreshSnapshotButton2"
                Accessible.name: "Refresh snapshot"
                enabled: !backend.busy
                onClicked: backend.requestSnapshot()
            }
            Button {
                text: "Export H1 JSON…"
                objectName: "h1ExportButton"
                Accessible.name: "Export read-only H1 15-block snapshot as JSON file"
                enabled: backend.connected
                onClicked: root.q1Cmd("export_h1", {})
            }
            Button {
                text: "Save H1 export…"
                objectName: "h1SaveButtonDiag"
                Accessible.name: "Save last H1 export to a chosen file"
                enabled: root.h1ExportDoc !== null
                onClicked: diagH1SaveDialog.open()
            }
            Button {
                text: "Copy log"
                objectName: "copyLogButton"
                Accessible.name: "Copy sanitized log to clipboard"
                onClicked: backend.copyLogToClipboard()
            }
            Item { Layout.fillWidth: true }
            Label {
                objectName: "diagSimLabel"
                text: backend.demoSourceLabel !== "" ? backend.demoSourceLabel
                     : (backend.simulated ? "SIMULATOR — FIXTURE DATA, NOT HARDWARE" : "")
                color: "#d9c8ff"; font.pixelSize: 11; font.bold: true
            }
        }
        Label {
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.fillWidth: true
            objectName: "diagCapabilities"
            text: {
                var c = root.caps || {};
                var parts = [];
                parts.push("Capabilities: real_apply_blocked=" + (c.real_apply_blocked ? "true" : "unknown")
                           + " · hardware_write=" + (c.hardware_write || "unknown"));
                if (c.live_measurement_capture)
                    parts.push("live capture: " + c.live_measurement_capture.status);
                if (c.limiter_controls)
                    parts.push("limiter: " + c.limiter_controls.status);
                if (c.peq_band_bypass)
                    parts.push("band bypass: " + c.peq_band_bypass.status);
                if (c.routing_mode_change)
                    parts.push("routing mode: " + c.routing_mode_change.status);
                if (c.globals_edit)
                    parts.push("globals edit: " + c.globals_edit.status);
                var ev = c.evidence || {};
                parts.push("Evidence: ACK " + (ev.ack_verified ? "verified" : "not claimed")
                           + " · RAM readback " + (ev.ram_readback_verified ? "verified" : "no")
                           + " · DSP effect not claimed · EEPROM persistence not claimed");
                return parts.join("  ·  ");
            }
            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
        }
        Label {
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.fillWidth: true
            objectName: "diagWarnings"
            text: {
                var w = (root.snapshotDoc && root.snapshotDoc.warnings) ? root.snapshotDoc.warnings.join("  ·  ") : "";
                var l = (root.snapshotDoc && root.snapshotDoc.limitations) ? root.snapshotDoc.limitations.join("  ·  ") : "";
                var h = root.h1ExportDoc ? ("H1 last export: " + (root.h1ExportDoc.status || "unknown")) : "";
                return (w ? ("Warnings: " + w + "\n") : "") + (l ? ("Limitations: " + l) : "No snapshot yet — connect for diagnostics detail.")
                       + (h ? ("\n" + h) : "");
            }
            color: "#c9a227"; font.pixelSize: 11; wrapMode: Text.Wrap
        }
        TextArea {
            id: logArea
            objectName: "logTextArea"
            Layout.fillWidth: true; Layout.fillHeight: true
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
            readOnly: true; selectByMouse: true
            text: backend.logText !== "" ? backend.logText : "— no log yet (connect or refresh diagnostics) —"
            font.family: "monospace"; font.pixelSize: 11; color: "#c3ccd8"
            background: Rectangle { color: "#191d24"; radius: 4 }
        }
        Label {
            Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.fillWidth: true; Layout.bottomMargin: 4
            objectName: "devicesSummary"
            text: {
                if (!backend.devicesJson) return "USB discovery: not run (Real mode → “List USB”). Enumeration is read-only; nothing is opened.";
                try {
                    var d = JSON.parse(backend.devicesJson);
                    if (d.error) return "USB discovery error: " + (d.error.code || "") + " — " + (d.error.message || "");
                    return "USB discovery: " + (d.devices ? d.devices.length : 0) + " matching device(s) enumerated (nothing opened). " + (d.note || "");
                } catch (e) { return "USB discovery: (unparseable)"; }
            }
            color: "#9aa4b2"; font.pixelSize: 11; wrapMode: Text.Wrap
        }
        FileDialog {
            id: diagH1SaveDialog
            objectName: "diagH1SaveDialog"
            fileMode: FileDialog.SaveFile
            nameFilters: ["JSON files (*.json)"]
            onAccepted: {
                var txt = JSON.stringify(root.h1ExportDoc || {}, null, 2);
                backend.saveTextToFile(String(selectedFile).replace(/^file:\/\//, ""), txt);
            }
        }
    }

    // Q1-07 Medium-4: confirm before discarding a dirty draft. Pure UI
    // state — confirming only then disconnects/switches/closes; nothing
    // is ever written to hardware either way.
    Dialog {
        id: discardDialog
        objectName: "discardDirtyDialog"
        title: "Discard dirty draft?"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: {
            var act = root.pendingDiscardAction;
            root.pendingDiscardAction = "";
            if (act === "disconnect")
                backend.requestDisconnect();
            else if (act === "real" || act === "simulator")
                backend.selectedMode = act;
            else if (act === "close")
                Qt.quit();
        }
        onRejected: { root.pendingDiscardAction = ""; }
        Label {
            anchors.fill: parent
            wrapMode: Text.Wrap
            text: "The draft has unsaved changes (" + backend.dirtyCount + " field(s)). Disconnecting, switching source, or closing discards the draft. Nothing has been or will be written to the device. Continue?"
        }
    }

    onClosing: function (close) {
        // Q1-09 R2-L1: a close whose discard was already confirmed
        // (pendingDiscardAction === "close") must be allowed through so
        // the confirm -> Qt.quit() path can never reopen the dialog in a
        // loop if the quit is ever routed back through a window close.
        if (backend.dirtyCount > 0 && root.pendingDiscardAction !== "close") {
            close.accepted = false;
            root.pendingDiscardAction = "close";
            discardDialog.open();
        }
    }
}
