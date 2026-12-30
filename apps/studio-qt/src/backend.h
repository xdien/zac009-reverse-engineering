// ZAC Studio Q1 — C++ Backend QObject over the Rust C ABI JSON bridges.
//
// Presentation/threading glue only (see docs/architecture/q1-03-ui.md):
// all protocol, decoding, firmware gating, capability/draft/preset/
// analysis logic stays in crates/zac009-qtbridge; QML holds display state
// only and performs no business logic. This class owns no physics either.
//
// Threading (Q1-03):
// * Every blocking bridge call (Q0 and Q1) runs on a single dedicated
//   worker QThread (serial queue, matching the bridge's internal mutex).
//   The GUI thread never blocks on a bridge call.
// * Q1 commands are queued with a monotonically increasing request id
//   plus the caller's expected snapshot generation. A result whose
//   request id OR generation no longer matches is discarded untouched
//   (late replies after reconnect/transport switch can never repaint
//   stale data). At most one Q1 request is outstanding at a time; a new
//   request supersedes the previous one (its id is invalidated).
// * Every completed Q1 command is followed (when it changed state) by a
//   `get_state` refresh on the same worker, so QML always renders from
//   one coherent state document. The refreshed state is generation-
//   checked against the bridge's own `snapshot_generation` before it is
//   published; on a mismatch the older document is dropped.
// * Q0 methods/properties keep working unchanged (Q0 tests + behaviour).
//
// Safety: there is deliberately NO invokable here that sends/apply/writes
// anything to hardware. Draft edits go through `q1Command` to Rust
// `set_*` commands (draft-only); every physical-commit command name is
// refused in Rust with E_H2_NOT_REQUESTED (see q1-02-backend-api.md).
// The UI-visible "APPLY blocked" affordance only ever asks Rust to
// refuse it (`apply_to_device`) so the refusal message is real.
#ifndef ZAC_BACKEND_H
#define ZAC_BACKEND_H

#include <QObject>
#include <QString>

class QThread;

class BackendWorker;

class Backend : public QObject {
    Q_OBJECT
    // --- Q0 properties (unchanged) -----------------------------------------
    Q_PROPERTY(QString snapshotJson READ snapshotJson NOTIFY snapshotChanged)
    Q_PROPERTY(QString diagnosticsJson READ diagnosticsJson NOTIFY diagnosticsChanged)
    Q_PROPERTY(QString devicesJson READ devicesJson NOTIFY devicesChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    Q_PROPERTY(QString mode READ mode NOTIFY modeChanged)
    Q_PROPERTY(QString selectedMode READ selectedMode WRITE setSelectedMode NOTIFY selectedModeChanged)
    Q_PROPERTY(QString connectionState READ connectionState NOTIFY connectionStateChanged)
    Q_PROPERTY(QString connectionError READ connectionError NOTIFY connectionErrorChanged)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusMessageChanged)
    Q_PROPERTY(QString firmware READ firmware NOTIFY firmwareChanged)
    Q_PROPERTY(QString vidPid READ vidPid NOTIFY vidPidChanged)
    Q_PROPERTY(QString serial READ serial NOTIFY serialChanged)
    Q_PROPERTY(QString transport READ transport NOTIFY transportChanged)
    Q_PROPERTY(bool simulated READ simulated NOTIFY simulatedChanged)
    Q_PROPERTY(bool readOnly READ readOnly NOTIFY readOnlyChanged)
    Q_PROPERTY(QString source READ source NOTIFY sourceChanged)
    Q_PROPERTY(QString logText READ logText NOTIFY logTextChanged)
    Q_PROPERTY(QString lastUpdated READ lastUpdated NOTIFY lastUpdatedChanged)
    Q_PROPERTY(QString peqListText READ peqListText NOTIFY peqListTextChanged)
    Q_PROPERTY(int selectedChannel READ selectedChannel NOTIFY selectedChannelChanged)
    // Q1-01: bridge snapshot generation (0 = none yet). Bumped whenever a
    // new snapshot is applied, so QML/tests can detect stale generations.
    Q_PROPERTY(quint64 snapshotGeneration READ snapshotGeneration NOTIFY snapshotGenerationChanged)
    // --- Q1 properties (from zac_q1_state_json state documents) ------------
    // Coherent Q1 state JSON (snapshot + draft + capabilities). Empty while
    // nothing has been loaded yet; never synthesised in C++.
    Q_PROPERTY(QString q1StateJson READ q1StateJson NOTIFY q1StateChanged)
    // Bridge snapshot generation reported by the latest Q1 state document.
    Q_PROPERTY(quint64 q1Generation READ q1Generation NOTIFY q1StateChanged)
    // Draft source snapshot generation; 0 = no draft. Compare with
    // q1Generation to detect a draft that predates the visible snapshot.
    Q_PROPERTY(quint64 draftGeneration READ draftGeneration NOTIFY q1StateChanged)
    Q_PROPERTY(bool draftPresent READ draftPresent NOTIFY q1StateChanged)
    Q_PROPERTY(int dirtyCount READ dirtyCount NOTIFY q1StateChanged)
    Q_PROPERTY(QString draftOrigin READ draftOrigin NOTIFY q1StateChanged)
    Q_PROPERTY(int undoDepth READ undoDepth NOTIFY q1StateChanged)
    Q_PROPERTY(int redoDepth READ redoDepth NOTIFY q1StateChanged)
    // Capabilities JSON object text ({} until first state load).
    Q_PROPERTY(QString capabilitiesJson READ capabilitiesJson NOTIFY q1StateChanged)
    // Last Q1 error code/message from Rust ("" = no error). Survives until
    // the next successful command of any kind.
    Q_PROPERTY(QString lastErrorCode READ lastErrorCode NOTIFY lastErrorChanged)
    Q_PROPERTY(QString lastErrorMessage READ lastErrorMessage NOTIFY lastErrorChanged)
    // Request id of the most recently completed Q1 command; 0 = none.
    Q_PROPERTY(quint64 lastCompletedRequestId READ lastCompletedRequestId NOTIFY requestCompleted)
    // Explicit demo/testing source label (empty normally; e.g.
    // "REAL MOCK FIXTURE — NOT HARDWARE" for smoke captures only).
    Q_PROPERTY(QString demoSourceLabel READ demoSourceLabel NOTIFY demoSourceLabelChanged)

public:
    explicit Backend(QObject *parent = nullptr);
    ~Backend() override;

    Backend(const Backend &) = delete;
    Backend &operator=(const Backend &) = delete;

    QString snapshotJson() const { return m_snapshotJson; }
    QString diagnosticsJson() const { return m_diagnosticsJson; }
    QString devicesJson() const { return m_devicesJson; }
    bool busy() const { return m_busy; }
    bool connected() const { return m_connected; }
    QString mode() const { return m_mode; }
    QString selectedMode() const { return m_selectedMode; }
    QString connectionState() const { return m_connectionState; }
    QString connectionError() const { return m_connectionError; }
    QString statusMessage() const { return m_statusMessage; }
    QString firmware() const { return m_firmware; }
    QString vidPid() const { return m_vidPid; }
    QString serial() const { return m_serial; }
    QString transport() const { return m_transport; }
    bool simulated() const { return m_simulated; }
    bool readOnly() const { return m_readOnly; }
    QString source() const { return m_source; }
    QString logText() const { return m_logText; }
    QString lastUpdated() const { return m_lastUpdated; }
    QString peqListText() const { return m_peqListText; }
    int selectedChannel() const { return m_selectedChannel; }
    quint64 snapshotGeneration() const { return m_snapshotGeneration; }
    QString q1StateJson() const { return m_q1StateJson; }
    quint64 q1Generation() const { return m_q1Generation; }
    quint64 draftGeneration() const { return m_draftGeneration; }
    bool draftPresent() const { return m_draftPresent; }
    int dirtyCount() const { return m_dirtyCount; }
    QString draftOrigin() const { return m_draftOrigin; }
    int undoDepth() const { return m_undoDepth; }
    int redoDepth() const { return m_redoDepth; }
    QString capabilitiesJson() const { return m_capabilitiesJson; }
    QString lastErrorCode() const { return m_lastErrorCode; }
    QString lastErrorMessage() const { return m_lastErrorMessage; }
    quint64 lastCompletedRequestId() const { return m_lastCompletedRequestId; }
    QString demoSourceLabel() const { return m_demoSourceLabel; }

    // Transport selection. Switching to a different mode while connected or
    // busy disconnects and clears all displayed snapshot/selection state
    // immediately; the disconnect itself is issued on the worker thread.
    void setSelectedMode(const QString &mode);

    Q_INVOKABLE void requestConnect();
    // Raw-JSON connect for tests (e.g. invalid-mode handling). QML does not
    // use this; ordinary connection always goes through requestConnect().
    Q_INVOKABLE void requestConnectJson(const QString &requestJson);
    Q_INVOKABLE void requestDisconnect();
    Q_INVOKABLE void requestSnapshot();
    Q_INVOKABLE void requestDiagnostics();
    Q_INVOKABLE void requestListDevices();
    Q_INVOKABLE void selectChannel(int index);
    Q_INVOKABLE bool copyLogToClipboard() const;
    // Validated file IO for user-chosen save/open dialogs (H1/preset
    // export + preset/measurement import). Q1-07 Medium-2: both enforce
    // the Rust `validate_export_path` policy (absolute path, real parent
    // directory, regular non-symlink target, 2 MiB cap) in C++; no
    // arbitrary read/write is exposed to QML. No protocol paths.
    Q_INVOKABLE bool saveTextToFile(const QString &path, const QString &text) const;
    Q_INVOKABLE QString readTextFile(const QString &path) const;

    // --- Q1 async command bridge -------------------------------------------
    // Queue one Q1 command on the worker thread. `requestJson` is a JSON
    // object `{"command":"<name>","args":{...}}`; `expectedGeneration` is
    // the bridge snapshot generation the caller based the edit on (0 =
    // don't care / read-only request). Returns the new request id (>0).
    // Results arrive via q1CommandFinished(requestId, command, ok,
    // errorCode, errorMessage, responseJson) and a state refresh follows;
    // superseded/late results are discarded and never emitted.
    Q_INVOKABLE quint64 q1Command(const QString &requestJson, quint64 expectedGeneration);
    // Queue a pure `get_state` refresh (no command round-trip).
    Q_INVOKABLE quint64 requestQ1State(quint64 expectedGeneration);
    // Explicitly ask Rust to refuse a physical apply (demonstrates the
    // real E_H2_NOT_REQUESTED refusal; never reaches any write path).
    Q_INVOKABLE quint64 requestBlockedApply();
    // Convenience builders used by QML editing controls. They only build
    // the JSON request envelope; every bound/validation lives in Rust.
    Q_INVOKABLE quint64 setPeqBand(const QString &channelLabel, int band, double freqHz,
                                   double gainDb, double bandwidthOctaves,
                                   quint64 expectedGeneration);
    Q_INVOKABLE quint64 setOutput(const QString &channelLabel, bool enabled, bool inverted,
                                  double gainDb, quint64 expectedGeneration);
    Q_INVOKABLE quint64 setDelayRawProvisional(const QString &channelLabel, int delayRaw,
                                               quint64 expectedGeneration);
    Q_INVOKABLE quint64 setCrossover(const QString &channelLabel, int hpfHz, int lpfHz,
                                     quint64 expectedGeneration);
    Q_INVOKABLE quint64 setRoutingLane(const QString &channelLabel, int lane, int value,
                                       quint64 expectedGeneration);
    // Screenshot-smoke hook only (main.cpp env ZAC_QT_SMOKE_DEMO_LABEL):
    // labels the visible source as a mock fixture. Never set by the UI.
    Q_INVOKABLE void setDemoSourceLabel(const QString &label);

signals:
    // Q0 signals (unchanged).
    void snapshotChanged();
    void diagnosticsChanged();
    void devicesChanged();
    void busyChanged();
    void connectedChanged();
    void modeChanged();
    void selectedModeChanged();
    void connectionStateChanged();
    void connectionErrorChanged();
    void statusMessageChanged();
    void firmwareChanged();
    void vidPidChanged();
    void serialChanged();
    void transportChanged();
    void simulatedChanged();
    void readOnlyChanged();
    void sourceChanged();
    void logTextChanged();
    void lastUpdatedChanged();
    void peqListTextChanged();
    void selectedChannelChanged();
    void snapshotGenerationChanged();
    // Q1 signals.
    void q1StateChanged();
    void lastErrorChanged();
    void demoSourceLabelChanged();
    // Emitted once per accepted Q1 command completion (never for
    // discarded stale results). responseJson is the raw Rust reply.
    void q1CommandFinished(quint64 requestId, const QString &command, bool ok,
                           const QString &errorCode, const QString &errorMessage,
                           const QString &responseJson);
    void requestCompleted();

private:
    enum class TaskKind { Connect, Disconnect, Snapshot, Diagnostics, ListDevices };

    void dispatch(TaskKind kind, const QString &requestJson = QString());
    void onWorkerResult(int kind, quint64 generation, const QString &jsonText, bool isNull);
    void applySnapshot(const class QJsonObject &doc, const QString &rawJson, bool keepRaw = false);
    void clearDisplayedState(const QString &message);
    void rebuildPeqListText();
    void setBusy(bool busy);
    void setStatusMessage(const QString &message);

    // Q1 plumbing.
    // Returns true when the reply may publish state (id matches the
    // outstanding request and its generation is not stale).
    bool onQ1WorkerResult(quint64 requestId, quint64 expectedGeneration, const QString &kind,
                          const QString &command, const QString &jsonText, bool isNull);
    void publishQ1State(const class QJsonObject &doc, const QString &rawJson);
    void setLastError(const QString &code, const QString &message);
    void clearQ1DisplayedState();

    QThread *m_thread = nullptr;
    BackendWorker *m_worker = nullptr;
    quint64 m_generation = 0; // Q0 task generation (unchanged semantics)
    bool m_busy = false;

    QString m_snapshotJson;
    QString m_diagnosticsJson;
    QString m_devicesJson;
    bool m_connected = false;
    QString m_mode = QStringLiteral("none");
    QString m_selectedMode = QStringLiteral("simulator");
    QString m_connectionState = QStringLiteral("disconnected");
    QString m_connectionError;
    QString m_statusMessage = QStringLiteral("Disconnected");
    QString m_firmware;
    QString m_vidPid;
    QString m_serial;
    QString m_transport;
    bool m_simulated = false;
    bool m_readOnly = true;
    QString m_source;
    QString m_logText;
    QString m_lastUpdated;
    QString m_peqListText;
    int m_selectedChannel = -1;
    quint64 m_snapshotGeneration = 0;

    // Q1 state.
    quint64 m_q1RequestSeq = 0;      // monotonic request id allocator
    quint64 m_q1OutstandingId = 0;   // the only id whose reply is accepted
    quint64 m_q1OutstandingGen = 0;  // generation that request was based on
    bool m_q1Busy = false;
    QString m_q1StateJson;
    quint64 m_q1Generation = 0;
    quint64 m_draftGeneration = 0;
    bool m_draftPresent = false;
    int m_dirtyCount = 0;
    QString m_draftOrigin;
    int m_undoDepth = 0;
    int m_redoDepth = 0;
    QString m_capabilitiesJson = QStringLiteral("{}");
    QString m_lastErrorCode;
    QString m_lastErrorMessage;
    quint64 m_lastCompletedRequestId = 0;
    QString m_demoSourceLabel;
};

#endif // ZAC_BACKEND_H
