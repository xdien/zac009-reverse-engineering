// ZAC Studio Q0 — thin C++ Backend QObject over the Rust C ABI JSON bridge.
//
// Presentation/threading glue only (see docs/architecture/q0-02-qt-ui.md):
// all protocol, decoding, firmware gating and evidence labelling stay in
// crates/zac009-qtbridge. This class owns no business logic and exposes no
// write/apply/send slot of any kind; the bridge itself has no write API.
//
// Threading: every blocking bridge call runs on a single dedicated worker
// QThread (serial queue, matching the bridge's internal mutex). Results are
// marshalled back to the GUI thread via a queued signal. Each request bumps
// a generation counter; results arriving for an older generation (after a
// disconnect or transport switch) are dropped, never applied. An in-flight
// Rust call cannot be preempted, but its result is never shown.
#ifndef ZAC_BACKEND_H
#define ZAC_BACKEND_H

#include <QObject>
#include <QString>

class QThread;

class BackendWorker;

class Backend : public QObject {
    Q_OBJECT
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

signals:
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

private:
    enum class TaskKind { Connect, Disconnect, Snapshot, Diagnostics, ListDevices };

    void dispatch(TaskKind kind, const QString &requestJson = QString());
    void onWorkerResult(int kind, quint64 generation, const QString &jsonText, bool isNull);
    void applySnapshot(const class QJsonObject &doc, const QString &rawJson, bool keepRaw = false);
    void clearDisplayedState(const QString &message);
    void rebuildPeqListText();
    void setBusy(bool busy);
    void setStatusMessage(const QString &message);

    QThread *m_thread = nullptr;
    BackendWorker *m_worker = nullptr;
    quint64 m_generation = 0;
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
};

#endif // ZAC_BACKEND_H
