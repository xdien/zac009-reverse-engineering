import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// ZAC Studio Q0 — read-only workstation. Dark graphite, original layout.
// All values come from the `backend` context property (Rust bridge snapshot);
// unknown values are shown as unknown, never as dummy zeros. There is no
// editable control anywhere in this file.
ApplicationWindow {
    id: root
    visible: true
    width: 1280
    height: 720
    minimumWidth: 1024
    minimumHeight: 600
    title: "ZAC Studio — Q0 read-only workstation"
    color: "#1b1e24"
    objectName: "mainWindow"

    // ---- parsed snapshot helpers (display state only) ----------------------
    property var snapshot: {
        try { return backend.snapshotJson ? JSON.parse(backend.snapshotJson) : null; }
        catch (e) { return null; }
    }
    property var diagnostics: {
        try { return backend.diagnosticsJson ? JSON.parse(backend.diagnosticsJson) : null; }
        catch (e) { return null; }
    }
    property var channels: (snapshot && snapshot.channels) ? snapshot.channels : []
    property var selectedChannelData: (backend.selectedChannel >= 0 && channels[backend.selectedChannel])
                                     ? channels[backend.selectedChannel] : null
    property int currentTab: 0

    function fmtNum(v, unit) {
        return (v === null || v === undefined) ? "unknown" : (v + unit);
    }
    function fmtDb(v) { return fmtNum(v, " dB"); }
    function fmtHz(v) {
        if (v === null || v === undefined) return "unknown";
        return v >= 1000 ? (Math.round(v / 100) / 10) + " kHz" : v + " Hz";
    }
    function statusOf(obj) {
        if (!obj || typeof obj !== "object") return "unknown";
        return obj.status ? obj.status : "unknown";
    }
    function fieldText(obj, key, formatFn) {
        if (!obj || obj[key] === null || obj[key] === undefined) return "unknown";
        return formatFn ? formatFn(obj[key]) : String(obj[key]);
    }

    Component.onCompleted: {
        // Screenshot-smoke hook injected by main.cpp from
        // ZAC_QT_SMOKE_VIEW=diagnostics. Normal launches stay on Workstation.
        if (typeof smokeView !== "undefined" && smokeView === "diagnostics")
            root.currentTab = 1;
    }

    palette.window: "#1b1e24"
    palette.windowText: "#d7dce4"
    palette.base: "#23272f"
    palette.alternateBase: "#262b33"
    palette.text: "#d7dce4"
    palette.button: "#2b3038"
    palette.buttonText: "#d7dce4"
    palette.highlight: "#3d7ea6"
    palette.highlightedText: "#ffffff"

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // ---- top toolbar ----------------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 46
            color: "#22262e"
            objectName: "toolbar"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 8
                Label {
                    text: "ZAC Studio"
                    font.pixelSize: 16
                    font.bold: true
                    color: "#e8edf3"
                }
                Label {
                    text: "Q0 · READ-ONLY"
                    font.pixelSize: 11
                    font.bold: true
                    color: "#7fb2d9"
                }
                Rectangle {
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 24
                    Layout.alignment: Qt.AlignVCenter
                    color: "#3a4049"
                }
                Label { text: "Mode:"; color: "#9aa4b2"; font.pixelSize: 12 }
                ComboBox {
                    id: modeCombo
                    objectName: "modeCombo"
                    Layout.preferredWidth: 190
                    model: ["Simulator (fixtures)", "Real USB HID"]
                    currentIndex: backend.selectedMode === "real" ? 1 : 0
                    enabled: !backend.connected
                    onCurrentIndexChanged: {
                        backend.selectedMode = (currentIndex === 1) ? "real" : "simulator";
                    }
                    contentItem: Text {
                        leftPadding: 8
                        rightPadding: 24
                        text: modeCombo.displayText
                        font.pixelSize: 12
                        color: "#d7dce4"
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }
                Button {
                    id: connectBtn
                    objectName: "connectButton"
                    text: backend.connected ? "Disconnect" : "Connect"
                    enabled: !backend.busy
                    Layout.preferredWidth: 104
                    onClicked: {
                        if (backend.connected)
                            backend.requestDisconnect();
                        else
                            backend.requestConnect();
                    }
                }
                Button {
                    text: "Refresh"
                    objectName: "refreshButton"
                    enabled: !backend.busy
                    Layout.preferredWidth: 80
                    onClicked: backend.requestSnapshot()
                }
                Button {
                    text: "List USB"
                    objectName: "listDevicesButton"
                    enabled: !backend.busy && backend.selectedMode === "real"
                    Layout.preferredWidth: 84
                    onClicked: backend.requestListDevices()
                }
                Item { Layout.fillWidth: true }
                Label {
                    text: "Status: " + backend.statusMessage
                    objectName: "statusLabel"
                    color: backend.connected ? "#8fd694" : "#d7dce4"
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    Layout.maximumWidth: 320
                }
                Label {
                    text: "Firmware: " + (backend.firmware !== "" ? backend.firmware : "unknown")
                    objectName: "firmwareLabel"
                    color: "#9aa4b2"
                    font.pixelSize: 12
                }
                Rectangle {
                    color: "#3a2f14"
                    border.color: "#c9a227"
                    border.width: 1
                    radius: 3
                    implicitWidth: roLabel.implicitWidth + 12
                    implicitHeight: 22
                    Label {
                        id: roLabel
                        anchors.centerIn: parent
                        text: "READ-ONLY"
                        objectName: "readOnlyLabel"
                        color: "#e8c96a"
                        font.pixelSize: 11
                        font.bold: true
                    }
                }
                Label {
                    text: backend.lastUpdated !== "" ? backend.lastUpdated : "—"
                    objectName: "timestampLabel"
                    color: "#8b95a5"
                    font.pixelSize: 11
                    Layout.minimumWidth: 62
                }
            }
        }

        // ---- simulator / mode banners ---------------------------------------
        Rectangle {
            id: simulatorBanner
            objectName: "simulatorBanner"
            Layout.fillWidth: true
            visible: backend.simulated
            implicitHeight: visible ? 28 : 0
            color: "#4a3a12"
            Text {
                anchors.centerIn: parent
                text: "SIMULATOR — FIXTURE DATA, NOT HARDWARE"
                objectName: "simulatorBannerText"
                color: "#ffd97a"
                font.pixelSize: 13
                font.bold: true
            }
        }
        Rectangle {
            id: disconnectedBanner
            objectName: "disconnectedBanner"
            Layout.fillWidth: true
            visible: !backend.connected
            implicitHeight: 34
            color: "#23272f"
            Text {
                anchors.centerIn: parent
                width: parent.width - 24
                horizontalAlignment: Text.AlignHCenter
                text: backend.busy ? "Working… (bridge call on worker thread)"
                      : (backend.connectionError !== ""
                         ? ("Not connected — " + backend.connectionState + ": " + backend.connectionError)
                         : "Not connected — select Simulator (fixtures) or Real USB HID, then Connect. Nothing connects automatically.")
                objectName: "disconnectedBannerText"
                color: "#aeb7c4"
                font.pixelSize: 12
                elide: Text.ElideRight
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: backend.connected && !backend.simulated
            implicitHeight: 26
            color: "#1e3324"
            Text {
                anchors.centerIn: parent
                text: "REAL USB HID — source: " + (backend.source !== "" ? backend.source : "unknown")
                      + "  ·  transport: " + (backend.transport !== "" ? backend.transport : "unknown")
                objectName: "realBannerText"
                color: "#a9dfb4"
                font.pixelSize: 12
                elide: Text.ElideRight
                width: parent.width - 16
                horizontalAlignment: Text.AlignHCenter
            }
        }

        // ---- compact nav ------------------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            color: "#1e2229"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                spacing: 6
                Button {
                    text: "Workstation"
                    objectName: "navWorkstation"
                    highlighted: root.currentTab === 0
                    onClicked: root.currentTab = 0
                }
                Button {
                    text: "Diagnostics"
                    objectName: "navDiagnostics"
                    highlighted: root.currentTab === 1
                    onClicked: root.currentTab = 1
                }
                Label {
                    text: "Presets / Write / Limiter: Q1 — not implemented"
                    objectName: "q1Label"
                    color: "#77808e"
                    font.pixelSize: 11
                    font.italic: true
                }
                Item { Layout.fillWidth: true }
                Label {
                    text: backend.simulated ? "SIMULATOR — FIXTURE DATA, NOT HARDWARE"
                         : (backend.connected ? "Real device (read-only)" : "No device connected")
                    objectName: "modeIdentityLabel"
                    color: backend.simulated ? "#ffd97a" : "#9aa4b2"
                    font.pixelSize: 11
                    font.bold: backend.simulated
                    elide: Text.ElideRight
                }
            }
        }

        // ---- workstation page -------------------------------------------------
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.currentTab

            // Page 0: workstation
            ColumnLayout {
                spacing: 6

                // H1..H10 channel strip
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 64
                    Layout.leftMargin: 8
                    Layout.rightMargin: 8
                    Layout.topMargin: 6
                    color: "#20242c"
                    radius: 4
                    objectName: "channelStrip"
                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 6
                        spacing: 6
                        Repeater {
                            model: 10
                            delegate: Rectangle {
                                required property int index
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 4
                                color: backend.selectedChannel === index ? "#31597a" : "#2a2f38"
                                border.color: backend.selectedChannel === index ? "#7fb2d9" : "#3a4049"
                                border.width: 1
                                opacity: enabled ? 1.0 : 0.55
                                property var ch: root.channels[index] || null
                                property string chLabel: ch && ch.label ? ch.label : ("H" + (index + 1))
                                property string sub: {
                                    if (!root.snapshot || !backend.connected)
                                        return "unknown";
                                    if (ch && (ch.data_status === "unknown" || !ch.data_status))
                                        return "unknown";
                                    var g = (ch.gain_db === null || ch.gain_db === undefined) ? "unknown" : (ch.gain_db + " dB");
                                    var m = ch.muted === null || ch.muted === undefined ? "?" : (ch.muted ? "muted" : "on");
                                    return g + " · " + m;
                                }
                                Column {
                                    anchors.centerIn: parent
                                    spacing: 1
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: parent.parent.chLabel
                                        color: "#e8edf3"
                                        font.pixelSize: 15
                                        font.bold: true
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: parent.parent.sub
                                        color: "#9aa4b2"
                                        font.pixelSize: 10
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        visible: (index === 8 || index === 9) && backend.connected
                                        text: index === 8 ? "Sub*" : "Center*"
                                        color: "#c9a227"
                                        font.pixelSize: 9
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    enabled: backend.connected
                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                    onClicked: backend.selectChannel(index)
                                }
                                Component.onCompleted: {
                                    // expose for tests via objectName hierarchy
                                }
                            }
                        }
                    }
                }
                Label {
                    Layout.leftMargin: 12
                    Layout.fillWidth: true
                    text: "* Sub / Center are owner-observed labels (not manufacturer-confirmed), as reported by the bridge."
                    color: "#77808e"
                    font.pixelSize: 10
                    objectName: "ownerNoteLabel"
                }

                // Graph + detail side by side
                RowLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.leftMargin: 8
                    Layout.rightMargin: 8
                    Layout.bottomMargin: 8
                    spacing: 8

                    // Frequency response panel
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumWidth: 420
                        color: "#20242c"
                        radius: 4
                        objectName: "responsePanel"
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 8
                            spacing: 4
                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    text: "Frequency response — " + (root.selectedChannelData
                                          ? (root.selectedChannelData.label || ("H" + (backend.selectedChannel + 1)))
                                          : "no channel selected")
                                    objectName: "responseTitle"
                                    color: "#e8edf3"
                                    font.pixelSize: 13
                                    font.bold: true
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Rectangle {
                                    width: 14; height: 3; color: "#7fd4ff"
                                    Layout.alignment: Qt.AlignVCenter
                                }
                                Label {
                                    text: "nominal combined response (Rust model)"
                                    color: "#9aa4b2"; font.pixelSize: 11
                                }
                            }
                            Label {
                                Layout.fillWidth: true
                                objectName: "responseCaption"
                                text: {
                                    var base = backend.simulated
                                        ? "SIMULATOR FIXTURE — ILLUSTRATIVE, NOT MEASURED  ·  CALCULATED FILTER RESPONSE (NOMINAL) — NOT ACOUSTIC MEASUREMENT"
                                        : "CALCULATED FILTER RESPONSE (NOMINAL) — NOT ACOUSTIC MEASUREMENT";
                                    var resp = (root.selectedChannelData && root.selectedChannelData.response) ? root.selectedChannelData.response : null;
                                    if (resp && resp.model_status === "nominal_unmeasured") {
                                        if (resp.combined_status === "partial_excludes_unknown_crossover")
                                            base += "  ·  PARTIAL: unknown crossover excluded (see metadata)";
                                        if (resp.sample_rate_status === "assumed_48000_not_verified")
                                            base += "  ·  Fs 48 kHz ASSUMED (not verified)";
                                    }
                                    return base;
                                }
                                color: "#e8c96a"
                                font.pixelSize: 10
                                font.bold: true
                                wrapMode: Text.Wrap
                            }
                            Canvas {
                                id: respCanvas
                                objectName: "responseCanvas"
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumHeight: 220
                                onPaint: drawResponse()
                                Component.onCompleted: requestPaint()
                                Connections {
                                    target: root
                                    function onSelectedChannelDataChanged() { respCanvas.requestPaint(); }
                                    function onChannelsChanged() { respCanvas.requestPaint(); }
                                }
                                Connections {
                                    target: respCanvas
                                    function onWidthChanged() { respCanvas.requestPaint(); }
                                    function onHeightChanged() { respCanvas.requestPaint(); }
                                }
                                function drawResponse() {
                                    var ctx = getContext("2d");
                                    ctx.resetTransform();
                                    ctx.fillStyle = "#191d24";
                                    ctx.fillRect(0, 0, width, height);
                                    var L = 46, R = 14, T = 12, B = 30;
                                    var pw = Math.max(10, width - L - R);
                                    var ph = Math.max(10, height - T - B);
                                    function xOf(f) { return L + pw * (Math.log(f / 20) / Math.log(1000)); }
                                    function yOf(db) { return T + ph * (1 - (db + 24) / 48); }
                                    // grid: dB lines
                                    ctx.strokeStyle = "#2e343f";
                                    ctx.lineWidth = 1;
                                    ctx.fillStyle = "#8b95a5";
                                    ctx.font = "10px sans-serif";
                                    ctx.textAlign = "right";
                                    var dbSteps = [-24, -12, 0, 12, 24];
                                    for (var i = 0; i < dbSteps.length; i++) {
                                        var yy = yOf(dbSteps[i]);
                                        ctx.beginPath(); ctx.moveTo(L, yy); ctx.lineTo(L + pw, yy); ctx.stroke();
                                        ctx.fillText(dbSteps[i] + "", L - 6, yy + 3);
                                    }
                                    // 0 dB emphasised
                                    ctx.strokeStyle = "#46536a";
                                    ctx.beginPath(); ctx.moveTo(L, yOf(0)); ctx.lineTo(L + pw, yOf(0)); ctx.stroke();
                                    // grid: freq lines (decades + standard marks)
                                    ctx.textAlign = "center";
                                    var freqMarks = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
                                    var freqLabels = ["20", "50", "100", "200", "500", "1k", "2k", "5k", "10k", "20k"];
                                    ctx.strokeStyle = "#2e343f";
                                    for (var j = 0; j < freqMarks.length; j++) {
                                        var xx = xOf(freqMarks[j]);
                                        ctx.beginPath(); ctx.moveTo(xx, T); ctx.lineTo(xx, T + ph); ctx.stroke();
                                        ctx.fillText(freqLabels[j], xx, T + ph + 16);
                                    }
                                    ctx.fillText("Hz (log scale)", L + pw / 2, height - 4);
                                    ctx.textAlign = "left";
                                    ctx.fillText("dB", 4, T + 2);

                                    var ch = root.selectedChannelData;
                                    var resp = (ch && ch.response) ? ch.response : null;
                                    var traces = (resp && resp.traces) ? resp.traces : null;
                                    var freqs = (resp && resp.frequencies_hz) ? resp.frequencies_hz : [];
                                    var combined = (traces && traces.combined_db) ? traces.combined_db : [];
                                    if (!backend.connected || !resp || resp.model_status !== "nominal_unmeasured"
                                        || combined.length === 0 || freqs.length !== combined.length) {
                                        ctx.fillStyle = "#9aa4b2";
                                        ctx.font = "13px sans-serif";
                                        ctx.textAlign = "center";
                                        var why = !backend.connected ? "Connect to see the calculated response"
                                            : (resp && resp.error ? ("Response unavailable: " + resp.error)
                                                                   : "Response unavailable for selected channel (unknown)");
                                        ctx.fillText(why, width / 2, height / 2);
                                        return;
                                    }
                                    // Q1-01: plot the Rust nominal model traces for
                                    // THIS channel only (combined = PEQ cascade +
                                    // nominal crossover from decoded cutoffs +
                                    // decoded gain when present). QML computes no
                                    // filter math itself; the legend/caption and
                                    // excluded-component metadata define semantics.
                                    function strokeTrace(values, style, lw) {
                                        ctx.strokeStyle = style;
                                        ctx.lineWidth = lw;
                                        ctx.beginPath();
                                        for (var s = 0; s < values.length; s++) {
                                            var px = xOf(freqs[s]);
                                            var py = yOf(Math.max(-24, Math.min(24, values[s])));
                                            if (s === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
                                        }
                                        ctx.stroke();
                                    }
                                    if (traces.peq_db && traces.peq_db.length === combined.length)
                                        strokeTrace(traces.peq_db, "#3d7ea6", 1);
                                    strokeTrace(combined, "#7fd4ff", 2);
                                    // Crossover cutoff markers (decoded frequencies;
                                    // family/order/slope remain UNKNOWN).
                                    ctx.fillStyle = "#ffd97a";
                                    ctx.font = "10px sans-serif";
                                    ctx.textAlign = "center";
                                    var markers = resp.crossover_markers || [];
                                    for (var mi = 0; mi < markers.length; mi++) {
                                        var mk = markers[mi];
                                        if (!mk || mk.freq_hz === null || mk.freq_hz === undefined) continue;
                                        var mx = xOf(mk.freq_hz);
                                        ctx.strokeStyle = "#c9a227";
                                        ctx.beginPath(); ctx.moveTo(mx, T); ctx.lineTo(mx, T + ph); ctx.stroke();
                                        ctx.fillText(mk.kind === "hpf_cutoff" ? "HPF" : "LPF", mx, T + 10);
                                    }
                                    // PEQ band markers (selected channel only)
                                    ctx.fillStyle = "#ffd97a";
                                    if (ch.peq) {
                                        for (var m2 = 0; m2 < ch.peq.length; m2++) {
                                            var bd = ch.peq[m2];
                                            if (!bd || bd.gain_db === null || bd.freq_hz === null) continue;
                                            if (bd.gain_db === 0) continue;
                                            var bx = xOf(bd.freq_hz);
                                            var by = yOf(Math.max(-24, Math.min(24, bd.gain_db)));
                                            ctx.beginPath(); ctx.arc(bx, by, 3, 0, Math.PI * 2); ctx.fill();
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Selected-channel detail (read-only)
                    Rectangle {
                        Layout.preferredWidth: 300
                        Layout.fillHeight: true
                        color: "#20242c"
                        radius: 4
                        objectName: "detailPanel"
                        ScrollView {
                            anchors.fill: parent
                            anchors.margins: 8
                            contentWidth: availableWidth
                            ColumnLayout {
                                width: parent.width
                                spacing: 3
                                Label {
                                    text: "Channel detail (read-only)"
                                    color: "#e8edf3"; font.pixelSize: 13; font.bold: true
                                    objectName: "detailTitle"
                                }
                                Label {
                                    text: root.selectedChannelData
                                          ? ((root.selectedChannelData.label || "") +
                                             (root.selectedChannelData.owner_note
                                              ? " — " + root.selectedChannelData.owner_note : ""))
                                          : "No channel selected"
                                    objectName: "detailChannel"
                                    color: "#7fb2d9"; font.pixelSize: 12; font.bold: true
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                DetailRow { label: "Data status"; value: root.selectedChannelData ? (root.selectedChannelData.data_status || "unknown") : "unknown" }
                                DetailRow { label: "Gain"; value: root.selectedChannelData ? fmtDb(root.selectedChannelData.gain_db) + "  [" + statusOf(root.selectedChannelData.gain) + "]" : "unknown" }
                                DetailRow { label: "Mute / enabled"; value: root.selectedChannelData ? (root.selectedChannelData.muted === null || root.selectedChannelData.muted === undefined ? "unknown" : (root.selectedChannelData.muted ? "muted" : "enabled")) : "unknown" }
                                DetailRow { label: "Polarity"; value: root.selectedChannelData ? ((root.selectedChannelData.inverted === null || root.selectedChannelData.inverted === undefined) ? "unknown" : (root.selectedChannelData.inverted ? "inverted" : "normal")) + "  [" + statusOf(root.selectedChannelData.polarity) + "]" : "unknown" }
                                DetailRow { label: "Delay"; value: root.selectedChannelData ? (root.selectedChannelData.delay_ms === null || root.selectedChannelData.delay_ms === undefined ? "unknown" : root.selectedChannelData.delay_ms + " ms") + "  [" + statusOf(root.selectedChannelData.delay) + "]" : "unknown" }
                                DetailRow { label: "HPF"; value: root.selectedChannelData ? fmtHz(root.selectedChannelData.hpf_freq_hz) + "  [" + statusOf(root.selectedChannelData.hpf) + "]" : "unknown" }
                                DetailRow { label: "LPF"; value: root.selectedChannelData ? fmtHz(root.selectedChannelData.lpf_freq_hz) + "  [" + statusOf(root.selectedChannelData.lpf) + "]" : "unknown" }
                                DetailRow { label: "PEQ bands"; value: root.selectedChannelData ? ((root.selectedChannelData.peq ? root.selectedChannelData.peq.length : 0) + " bands  [" + (root.selectedChannelData.peq_status || "unknown") + "]") : "unknown" }
                                DetailRow { label: "Unknown records"; value: root.selectedChannelData ? (root.selectedChannelData.unknown_records_status || "unknown") : "unknown" }
                                Label {
                                    text: "Limiter / unknown records are never shown as writable controls in Q0."
                                    objectName: "detailLimiterNote"
                                    color: "#77808e"; font.pixelSize: 10; wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Label {
                                    text: "Evidence: " + (root.snapshot && root.snapshot.evidence
                                          ? ("RAM readback " + (root.snapshot.evidence.ram_readback_verified ? "verified" : "no") +
                                             " · ACK " + (root.snapshot.evidence.ack_verified ? "verified" : "not claimed") +
                                             " · DSP effect not claimed · EEPROM persistence not claimed")
                                          : "unknown — connect first")
                                    objectName: "detailEvidence"
                                    color: "#9aa4b2"; font.pixelSize: 10; wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                // PEQ table summary (read-only, preformatted by C++)
                                TextArea {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 150
                                    readOnly: true
                                    selectByMouse: true
                                    objectName: "peqList"
                                    text: backend.peqListText !== "" ? backend.peqListText : "(no PEQ data — unknown)"
                                    font.family: "monospace"
                                    font.pixelSize: 9
                                    color: "#aeb7c4"
                                    background: Rectangle { color: "#191d24"; radius: 3 }
                                }
                            }
                        }

                        component DetailRow: RowLayout {
                            required property string label
                            required property string value
                            Layout.fillWidth: true
                            spacing: 6
                            Label { text: label + ":"; color: "#8b95a5"; font.pixelSize: 11; Layout.preferredWidth: 104 }
                            Label {
                                text: value; color: "#d7dce4"; font.pixelSize: 11
                                elide: Text.ElideRight; Layout.fillWidth: true
                            }
                        }
                    }
                }
            }

            // Page 1: diagnostics
            ColumnLayout {
                spacing: 6
                Rectangle {
                    Layout.fillWidth: true
                    Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.topMargin: 6
                    implicitHeight: diagGrid.implicitHeight + 16
                    color: "#20242c"; radius: 4
                    GridLayout {
                        id: diagGrid
                        anchors.fill: parent
                        anchors.margins: 8
                        columns: 4
                        columnSpacing: 14
                        rowSpacing: 4
                        DiagLabel { k: "Connection state"; v: backend.connectionState }
                        DiagLabel { k: "Mode"; v: (backend.mode || "none") + (backend.simulated ? " (simulator)" : "") }
                        DiagLabel { k: "VID:PID"; v: backend.vidPid !== "" ? backend.vidPid : "unknown" }
                        DiagLabel { k: "Serial"; v: backend.serial !== "" ? backend.serial : "unknown" }
                        DiagLabel { k: "Transport"; v: backend.transport !== "" ? backend.transport : "unknown" }
                        DiagLabel { k: "Firmware"; v: backend.firmware !== "" ? backend.firmware : "unknown" }
                        DiagLabel { k: "Read-only"; v: backend.readOnly ? "true" : "false" }
                        DiagLabel { k: "Session"; v: backend.connected ? "connected + queried (ready)" : backend.connectionState }
                        DiagLabel { k: "Source"; v: backend.source !== "" ? backend.source : "unknown" }
                        DiagLabel { k: "Updated"; v: backend.lastUpdated !== "" ? backend.lastUpdated : "—" }
                        DiagLabel { k: "Error"; v: backend.connectionError !== "" ? backend.connectionError : "none" }
                        DiagLabel { k: "Status"; v: backend.statusMessage }
                        component DiagLabel: RowLayout {
                            required property string k
                            required property string v
                            spacing: 5
                            Label { text: k + ":"; color: "#8b95a5"; font.pixelSize: 11; Layout.preferredWidth: 118 }
                            Label {
                                text: v; color: "#d7dce4"; font.pixelSize: 11
                                elide: Text.ElideRight; Layout.maximumWidth: 260
                                objectName: "diag_" + k.replace(/[\s:]/g, "_")
                            }
                        }
                    }
                }
                RowLayout {
                    Layout.leftMargin: 8; Layout.rightMargin: 8
                    spacing: 6
                    Button {
                        text: "Refresh diagnostics"
                        objectName: "refreshDiagnosticsButton"
                        enabled: !backend.busy
                        onClicked: backend.requestDiagnostics()
                    }
                    Button {
                        text: "Refresh snapshot"
                        objectName: "refreshSnapshotButton2"
                        enabled: !backend.busy
                        onClicked: backend.requestSnapshot()
                    }
                    Button {
                        text: "Copy log"
                        objectName: "copyLogButton"
                        onClicked: backend.copyLogToClipboard()
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        text: backend.simulated ? "SIMULATOR — FIXTURE DATA, NOT HARDWARE" : ""
                        objectName: "diagSimLabel"
                        color: "#ffd97a"; font.pixelSize: 11; font.bold: true
                    }
                }
                // Warnings + limitations
                Label {
                    Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.fillWidth: true
                    objectName: "diagWarnings"
                    text: {
                        var w = (root.snapshot && root.snapshot.warnings) ? root.snapshot.warnings.join("  ·  ") : "";
                        var l = (root.snapshot && root.snapshot.limitations) ? root.snapshot.limitations.join("  ·  ") : "";
                        return (w ? ("Warnings: " + w + "\n") : "") + (l ? ("Limitations: " + l) : "No snapshot yet — connect for diagnostics detail.");
                    }
                    color: "#c9a227"; font.pixelSize: 11; wrapMode: Text.Wrap
                }
                // Copyable sanitized log
                TextArea {
                    id: logArea
                    objectName: "logTextArea"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.bottomMargin: 8
                    readOnly: true
                    selectByMouse: true
                    text: backend.logText !== "" ? backend.logText : "— no log yet (connect or refresh diagnostics) —"
                    font.family: "monospace"
                    font.pixelSize: 11
                    color: "#c3ccd8"
                    background: Rectangle { color: "#191d24"; radius: 4 }
                }
                // Discovered devices (real enumeration result, read-only JSON summary)
                Label {
                    Layout.leftMargin: 8; Layout.rightMargin: 8; Layout.fillWidth: true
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
            }
        }

        // ---- status bar ---------------------------------------------------------
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 26
            color: "#22262e"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 10
                Label {
                    text: backend.statusMessage
                    objectName: "statusBarLabel"
                    color: "#aeb7c4"; font.pixelSize: 11
                    elide: Text.ElideRight; Layout.fillWidth: true
                }
                Label {
                    text: "VID:PID " + (backend.vidPid !== "" ? backend.vidPid : "—") +
                          "  ·  " + (backend.transport !== "" ? backend.transport : "no transport") +
                          "  ·  FW " + (backend.firmware !== "" ? backend.firmware : "unknown")
                    objectName: "statusBarIdentity"
                    color: "#77808e"; font.pixelSize: 11
                }
                Label {
                    text: backend.busy ? "working…" : "ZAC Studio Q0 · read-only · no write path"
                    objectName: "statusBarBusy"
                    color: "#77808e"; font.pixelSize: 11
                }
            }
        }
    }
}
