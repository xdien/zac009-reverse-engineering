// See backend.h. Blocking Rust bridge calls run only on the worker thread.
#include "backend.h"

#include "zac_q0_bridge.h"

#include <QClipboard>
#include <QDateTime>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonArray>
#include <QStringList>
#include <QJsonDocument>
#include <QJsonObject>
#include <QThread>

// Runs on the worker thread: performs blocking bridge calls and returns
// their JSON text (empty + isNull when the bridge returned NULL).
//
// Kinds (legacy Q0 `runTask`): 0 Connect, 1 Disconnect, 2 Snapshot,
// 3 Diagnostics, 4 ListDevices — unchanged.
// Kinds (Q1): 10 = one `zac_q1_command_json`, 11 = one `zac_q1_state_json`,
// 12 = a Q1 command followed immediately by a state read (single queue
// slot, so the pair can never interleave with another bridge call).
class BackendWorker : public QObject {
    Q_OBJECT
public:
    explicit BackendWorker(QObject *parent = nullptr) : QObject(parent) {}

public slots:
    void runTask(int kind, quint64 generation, const QString &requestJson)
    {
        QString text;
        if (kind == 0) { // Connect
            const QByteArray req = requestJson.toUtf8();
            char *raw = zac_q0_connect_json(req.constData());
            text = take(raw);
        } else if (kind == 1) { // Disconnect
            text = take(zac_q0_disconnect());
        } else if (kind == 2) { // Snapshot
            text = take(zac_q0_snapshot());
        } else if (kind == 3) { // Diagnostics
            text = take(zac_q0_diagnostics());
        } else if (kind == 4) { // ListDevices
            text = take(zac_q0_list_devices());
        }
        const bool isNull = text.isNull();
        emit result(kind, generation, text, isNull);
    }

    // Q1 command; `commandName` is echoed back for signal routing only
    // (the authoritative command is inside the JSON reply).
    void runQ1Command(quint64 id, quint64 expectedGeneration, const QString &commandName,
                      const QString &requestJson)
    {
        const QByteArray req = requestJson.toUtf8();
        const QString text = take(zac_q1_command_json(req.constData()));
        emit q1Result(id, expectedGeneration, QStringLiteral("command"), commandName, text,
                      text.isNull());
    }

    // Q1 state read only.
    void runQ1State(quint64 id, quint64 expectedGeneration)
    {
        const QString text = take(zac_q1_state_json());
        emit q1Result(id, expectedGeneration, QStringLiteral("state"), QStringLiteral("get_state"),
                      text, text.isNull());
    }

    // Q1 command + state read atomically on this thread; the state text
    // rides along so the GUI publishes one coherent document.
    void runQ1CommandAndState(quint64 id, quint64 expectedGeneration, const QString &commandName,
                              const QString &requestJson)
    {
        const QByteArray req = requestJson.toUtf8();
        const QString text = take(zac_q1_command_json(req.constData()));
        const QString stateText = take(zac_q1_state_json());
        emit q1PairResult(id, expectedGeneration, commandName, text, text.isNull(), stateText,
                          stateText.isNull());
    }

signals:
    void result(int kind, quint64 generation, const QString &jsonText, bool isNull);
    void q1Result(quint64 id, quint64 expectedGeneration, const QString &kind,
                  const QString &command, const QString &jsonText, bool isNull);
    void q1PairResult(quint64 id, quint64 expectedGeneration, const QString &command,
                      const QString &jsonText, bool isNull, const QString &stateJsonText,
                      bool stateIsNull);

private:
    static QString take(char *raw)
    {
        if (!raw)
            return QString(); // null QString marks NULL return
        const QString text = QString::fromUtf8(raw);
        zac_q0_free(raw);
        return text;
    }
};

#include "backend.moc"

namespace {
QString stringOr(const QJsonObject &obj, const QString &key)
{
    const QJsonValue v = obj.value(key);
    if (v.isString())
        return v.toString();
    return {};
}
QString stringOrEmpty(const QJsonObject &obj, const QString &key)
{
    const QJsonValue v = obj.value(key);
    return v.isString() ? v.toString() : QStringLiteral("—");
}
// First finite numeric value among keys, or a sentinel.
double numberOr(const QJsonObject &obj, const QStringList &keys, double fallback)
{
    for (const QString &key : keys) {
        const QJsonValue v = obj.value(key);
        if (v.isDouble())
            return v.toDouble();
    }
    return fallback;
}
} // namespace

Backend::Backend(QObject *parent) : QObject(parent)
{
    zac_q0_init();
    m_thread = new QThread(this);
    m_thread->setObjectName(QStringLiteral("zac-bridge-worker"));
    m_worker = new BackendWorker();
    m_worker->moveToThread(m_thread);
    connect(m_worker, &BackendWorker::result, this, &Backend::onWorkerResult, Qt::QueuedConnection);
    connect(m_worker, &BackendWorker::q1Result, this, &Backend::onQ1WorkerResult,
            Qt::QueuedConnection);
    connect(m_worker, &BackendWorker::q1PairResult, this,
            [this](quint64 id, quint64 expectedGeneration, const QString &command,
                   const QString &jsonText, bool isNull, const QString &stateJsonText,
                   bool stateIsNull) {
                const bool accepted = onQ1WorkerResult(id, expectedGeneration,
                                                       QStringLiteral("pair"), command, jsonText,
                                                       isNull);
                // Publish the paired coherent state only when the command
                // reply itself was accepted (id AND generation matched).
                // Stale-generation replies are dropped untouched here too.
                if (accepted && !stateIsNull && !stateJsonText.isNull()) {
                    const QJsonDocument doc = QJsonDocument::fromJson(stateJsonText.toUtf8());
                    if (doc.isObject())
                        publishQ1State(doc.object(), stateJsonText);
                }
            },
            Qt::QueuedConnection);
    connect(m_thread, &QThread::finished, m_worker, &QObject::deleteLater);
    m_thread->start();
}

Backend::~Backend()
{
    // Invalidate any in-flight/late result, then stop the worker. The
    // worker only runs bounded bridge calls; quit() lets a queued call
    // finish before the thread exits, so no use-after-free is possible.
    ++m_generation;
    ++m_q1RequestSeq;
    m_q1OutstandingId = 0;
    if (m_thread) {
        m_thread->quit();
        m_thread->wait();
    }
}

void Backend::dispatch(TaskKind kind, const QString &requestJson)
{
    const quint64 generation = ++m_generation;
    setBusy(true);
    const int k = static_cast<int>(kind);
    QMetaObject::invokeMethod(m_worker, "runTask", Qt::QueuedConnection, Q_ARG(int, k),
                              Q_ARG(quint64, generation), Q_ARG(QString, requestJson));
}

void Backend::setBusy(bool busy)
{
    if (m_busy == busy)
        return;
    m_busy = busy;
    emit busyChanged();
}

void Backend::setStatusMessage(const QString &message)
{
    if (m_statusMessage == message)
        return;
    m_statusMessage = message;
    emit statusMessageChanged();
}

void Backend::setSelectedMode(const QString &mode)
{
    const QString normalized = (mode == QLatin1String("real")) ? QStringLiteral("real")
                                                               : QStringLiteral("simulator");
    if (m_selectedMode == normalized)
        return;
    m_selectedMode = normalized;
    emit selectedModeChanged();
    // Switching transport: drop everything stale right away and disconnect
    // on the worker. Never fall back to the other transport implicitly.
    // Q1 outstanding requests are invalidated first so a late reply can
    // never repaint the new (empty) session.
    ++m_q1RequestSeq;
    m_q1OutstandingId = 0;
    m_q1Busy = false;
    clearQ1DisplayedState();
    clearDisplayedState(QStringLiteral("Transport switched — disconnected"));
    dispatch(TaskKind::Disconnect);
}

void Backend::clearDisplayedState(const QString &message)
{
    m_snapshotJson.clear();
    emit snapshotChanged();
    m_diagnosticsJson.clear();
    emit diagnosticsChanged();
    m_devicesJson.clear();
    emit devicesChanged();
    m_connected = false;
    emit connectedChanged();
    m_mode = QStringLiteral("none");
    emit modeChanged();
    m_connectionState = QStringLiteral("disconnected");
    emit connectionStateChanged();
    m_connectionError.clear();
    emit connectionErrorChanged();
    m_firmware.clear();
    emit firmwareChanged();
    m_vidPid.clear();
    emit vidPidChanged();
    m_serial.clear();
    emit serialChanged();
    m_transport.clear();
    emit transportChanged();
    m_simulated = false;
    emit simulatedChanged();
    m_readOnly = true;
    emit readOnlyChanged();
    m_source.clear();
    emit sourceChanged();
    m_logText.clear();
    emit logTextChanged();
    m_lastUpdated.clear();
    emit lastUpdatedChanged();
    m_peqListText.clear();
    emit peqListTextChanged();
    m_selectedChannel = -1;
    emit selectedChannelChanged();
    ++m_snapshotGeneration;
    emit snapshotGenerationChanged();
    setStatusMessage(message);
}

void Backend::clearQ1DisplayedState()
{
    m_q1StateJson.clear();
    m_q1Generation = 0;
    m_draftGeneration = 0;
    m_draftPresent = false;
    m_dirtyCount = 0;
    m_draftOrigin.clear();
    m_undoDepth = 0;
    m_redoDepth = 0;
    m_capabilitiesJson = QStringLiteral("{}");
    emit q1StateChanged();
}

void Backend::setLastError(const QString &code, const QString &message)
{
    if (m_lastErrorCode == code && m_lastErrorMessage == message)
        return;
    m_lastErrorCode = code;
    m_lastErrorMessage = message;
    emit lastErrorChanged();
}

void Backend::requestConnect()
{
    const QString request = QStringLiteral("{\"mode\":\"%1\"}").arg(m_selectedMode);
    requestConnectJson(request);
}

void Backend::requestConnectJson(const QString &requestJson)
{
    // A new connect invalidates everything from the previous session, even
    // before the bridge call returns.
    ++m_q1RequestSeq;
    m_q1OutstandingId = 0;
    m_q1Busy = false;
    clearQ1DisplayedState();
    clearDisplayedState(QStringLiteral("Connecting…"));
    dispatch(TaskKind::Connect, requestJson);
}

void Backend::requestDisconnect()
{
    // Clear instantly (GUI thread); the bridge disconnect follows on the
    // worker and any older in-flight result is generation-dropped.
    m_generation++;
    ++m_q1RequestSeq;
    m_q1OutstandingId = 0;
    m_q1Busy = false;
    clearQ1DisplayedState();
    clearDisplayedState(QStringLiteral("Disconnected"));
    setBusy(true);
    QMetaObject::invokeMethod(m_worker, "runTask", Qt::QueuedConnection, Q_ARG(int, 1),
                              Q_ARG(quint64, m_generation), Q_ARG(QString, QString()));
}

void Backend::requestSnapshot()
{
    dispatch(TaskKind::Snapshot);
}

void Backend::requestDiagnostics()
{
    dispatch(TaskKind::Diagnostics);
}

void Backend::requestListDevices()
{
    dispatch(TaskKind::ListDevices);
}

void Backend::selectChannel(int index)
{
    const int clamped = (index < 0 || index > 9) ? -1 : index;
    if (m_selectedChannel == clamped)
        return;
    m_selectedChannel = clamped;
    emit selectedChannelChanged();
    rebuildPeqListText();
}

void Backend::rebuildPeqListText()
{
    QString text;
    if (m_connected && m_selectedChannel >= 0 && !m_snapshotJson.isEmpty()) {
        const QJsonDocument doc = QJsonDocument::fromJson(m_snapshotJson.toUtf8());
        if (doc.isObject()) {
            const QJsonArray channels = doc.object().value(QStringLiteral("channels")).toArray();
            if (m_selectedChannel < channels.size()) {
                const QJsonArray peq = channels.at(m_selectedChannel).toObject()
                                           .value(QStringLiteral("peq")).toArray();
                QStringList lines;
                lines.reserve(peq.size());
                for (const QJsonValue &value : peq) {
                    const QJsonObject band = value.toObject();
                    const auto freq = band.value(QStringLiteral("freq_hz"));
                    const auto gain = band.value(QStringLiteral("gain_db"));
                    const auto q = band.value(QStringLiteral("q"));
                    const QString freqText = freq.isNull() ? QStringLiteral("unknown")
                        : (freq.toDouble() >= 1000
                               ? QStringLiteral("%1 kHz").arg(QString::number(freq.toDouble() / 1000.0, 'f', 2))
                               : QStringLiteral("%1 Hz").arg(QString::number(freq.toDouble(), 'f', 0)));
                    const QString gainText = gain.isNull() ? QStringLiteral("unknown")
                                                           : QStringLiteral("%1 dB").arg(QString::number(gain.toDouble(), 'f', 1));
                    const QString qText = q.isNull() ? QStringLiteral("unknown")
                                                     : QStringLiteral("Q %1").arg(QString::number(q.toDouble(), 'f', 2));
                    lines << QStringLiteral("#%1  %2  ·  %3  ·  %4  [%5]")
                                 .arg(band.value(QStringLiteral("index")).toInt())
                                 .arg(freqText, gainText, qText,
                                      band.value(QStringLiteral("status")).toString(QStringLiteral("unknown")));
                }
                text = lines.join(QChar('\n'));
            }
        }
    }
    if (m_peqListText != text) {
        m_peqListText = text;
        emit peqListTextChanged();
    }
}

bool Backend::copyLogToClipboard() const
{
    const QString text = !m_logText.isEmpty() ? m_logText : m_diagnosticsJson;
    if (text.isEmpty() || !QGuiApplication::instance())
        return false;
    if (auto *clipboard = QGuiApplication::clipboard())
        clipboard->setText(text);
    else
        return false;
    return true;
}

namespace {
// Q1-07 Medium-2: C++ mirror of the Rust `validate_export_path` policy
// (crates/zac009-qtbridge/src/q1.rs). The QML file dialogs only ever pass
// user-chosen paths here, but the invokables themselves enforce the same
// rules so no caller can read/write arbitrary paths:
//  * absolute path with a safe file name (for writes: [A-Za-z0-9._-], no
//    leading dot, no ".."),
//  * parent must be an existing real directory (not a symlink),
//  * an existing target must be a regular file (not a symlink/dir/fifo).
bool parentIsRealDir(const QString &path)
{
    const QFileInfo parent(QFileInfo(path).absolutePath());
    return parent.exists() && parent.isDir() && !parent.isSymLink();
}

bool targetIsRegularOrAbsent(const QString &path)
{
    const QFileInfo info(path);
    if (!info.exists() && !info.isSymLink())
        return true;
    return info.isFile() && !info.isSymLink();
}

bool hasSafeFileName(const QString &path)
{
    const QString name = QFileInfo(path).fileName();
    if (name.isEmpty() || name.startsWith(QLatin1Char('.')) || name.contains(QStringLiteral("..")))
        return false;
    for (const QChar c : name) {
        if (!c.isLetterOrNumber() && c != QLatin1Char('-') && c != QLatin1Char('_')
            && c != QLatin1Char('.'))
            return false;
    }
    return true;
}
} // namespace

bool Backend::saveTextToFile(const QString &path, const QString &text) const
{
    if (path.isEmpty() || !QFileInfo(path).isAbsolute() || !hasSafeFileName(path)
        || !parentIsRealDir(path) || !targetIsRegularOrAbsent(path))
        return false;
    if (text.size() > 2 * 1024 * 1024)
        return false;
    QFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text | QIODevice::Truncate))
        return false;
    return file.write(text.toUtf8()) >= 0;
}

QString Backend::readTextFile(const QString &path) const
{
    // Read-side equivalence: absolute path, real parent directory, existing
    // regular non-symlink file, 2 MiB cap (same bounds as Rust
    // `read_file_text`). The strict write file-name charset is not applied
    // to reads (user-chosen measurement/preset names may contain spaces);
    // content is still fully validated by the Rust import commands.
    if (path.isEmpty() || !QFileInfo(path).isAbsolute() || !parentIsRealDir(path))
        return {};
    const QFileInfo info(path);
    if (!info.exists() || !info.isFile() || info.isSymLink() || info.size() > 2 * 1024 * 1024)
        return {};
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text))
        return {};
    return QString::fromUtf8(file.readAll());
}

void Backend::onWorkerResult(int kind, quint64 generation, const QString &jsonText, bool isNull)
{
    if (generation != m_generation)
        return; // stale response after disconnect/switch: ignore completely (a newer task owns busy)
    setBusy(false);

    if (isNull || jsonText.isNull()) {
        m_connectionError = QStringLiteral("Bridge returned no data (NULL).");
        emit connectionErrorChanged();
        setStatusMessage(QStringLiteral("Bridge error"));
        return;
    }

    const TaskKind taskKind = static_cast<TaskKind>(kind);
    const QJsonDocument doc = QJsonDocument::fromJson(jsonText.toUtf8());
    if (!doc.isObject()) {
        m_connectionError = QStringLiteral("Bridge returned invalid JSON.");
        emit connectionErrorChanged();
        setStatusMessage(QStringLiteral("Bridge error"));
        return;
    }
    const QJsonObject obj = doc.object();

    switch (taskKind) {
    case TaskKind::Connect:
    case TaskKind::Snapshot:
    case TaskKind::Disconnect:
        applySnapshot(obj, jsonText);
        break;
    case TaskKind::Diagnostics: {
        m_diagnosticsJson = jsonText;
        emit diagnosticsChanged();
        const QString log = stringOrEmpty(obj, QStringLiteral("log_text"));
        // diagnostics_json nests a full snapshot; surface its log/identity.
        if (obj.value(QStringLiteral("snapshot")).isObject()) {
            applySnapshot(obj.value(QStringLiteral("snapshot")).toObject(),
                          m_snapshotJson.isEmpty() ? jsonText : m_snapshotJson, true);
        } else if (log != QLatin1String("—")) {
            m_logText = log;
            emit logTextChanged();
        }
        setStatusMessage(m_connected ? QStringLiteral("Connected (read-only)")
                                     : QStringLiteral("Disconnected"));
        break;
    }
    case TaskKind::ListDevices:
        m_devicesJson = jsonText;
        emit devicesChanged();
        setStatusMessage(QStringLiteral("Device list refreshed"));
        break;
    }
}

void Backend::applySnapshot(const QJsonObject &doc, const QString &rawJson, bool keepRaw)
{
    ++m_snapshotGeneration;
    emit snapshotGenerationChanged();
    if (!keepRaw) {
        m_snapshotJson = rawJson;
        emit snapshotChanged();
    } else if (m_snapshotJson.isEmpty()) {
        m_snapshotJson = rawJson;
        emit snapshotChanged();
    }

    const QJsonObject conn = doc.value(QStringLiteral("connection")).toObject();
    const QString state = stringOr(conn, QStringLiteral("state"));
    const bool ready = (state == QLatin1String("ready"));
    const bool wasConnected = m_connected;

    m_mode = stringOr(doc, QStringLiteral("mode"));
    if (m_mode.isEmpty())
        m_mode = QStringLiteral("none");
    emit modeChanged();

    m_connectionState = state.isEmpty() ? QStringLiteral("disconnected") : state;
    emit connectionStateChanged();

    const QJsonValue err = conn.value(QStringLiteral("error"));
    m_connectionError = err.isString() ? err.toString() : QString();
    emit connectionErrorChanged();

    m_firmware = stringOr(doc, QStringLiteral("firmware"));
    if (m_firmware.isEmpty())
        m_firmware = stringOr(conn, QStringLiteral("firmware"));
    emit firmwareChanged();

    m_vidPid = stringOr(doc, QStringLiteral("vid_pid"));
    if (m_vidPid.isEmpty())
        m_vidPid = stringOr(conn, QStringLiteral("vid_pid"));
    emit vidPidChanged();

    m_serial = stringOr(doc, QStringLiteral("serial"));
    if (m_serial.isEmpty())
        m_serial = stringOr(conn, QStringLiteral("serial"));
    emit serialChanged();

    m_transport = stringOr(doc, QStringLiteral("transport"));
    if (m_transport.isEmpty())
        m_transport = stringOr(conn, QStringLiteral("transport"));
    emit transportChanged();

    const bool sim = doc.value(QStringLiteral("simulated")).toBool(false);
    if (m_simulated != sim) {
        m_simulated = sim;
        emit simulatedChanged();
    }
    m_readOnly = doc.value(QStringLiteral("read_only")).toBool(true);
    emit readOnlyChanged();

    m_source = stringOr(doc, QStringLiteral("source"));
    emit sourceChanged();

    const QString log = stringOr(doc, QStringLiteral("log_text"));
    if (!log.isEmpty()) {
        m_logText = log;
        emit logTextChanged();
    }

    m_connected = ready;
    emit connectedChanged();
    if (!ready) {
        // Not connected: no channel data may be shown (bridge already
        // returns explicit unknown channels, but selection stays cleared).
        if (wasConnected || m_selectedChannel != -1) {
            m_selectedChannel = -1;
            emit selectedChannelChanged();
        }
        if (m_connectionState == QLatin1String("disconnected") && m_connectionError.isEmpty())
            setStatusMessage(QStringLiteral("Disconnected"));
        else
            setStatusMessage(QStringLiteral("Connection failed: %1").arg(m_connectionState));
    } else {
        if (m_selectedChannel < 0)
            m_selectedChannel = 0;
        emit selectedChannelChanged();
        setStatusMessage(m_simulated ? QStringLiteral("Simulator connected (read-only)")
                                     : QStringLiteral("Connected (read-only)"));
    }
    m_lastUpdated = QDateTime::currentDateTime().toString(QStringLiteral("HH:mm:ss"));
    emit lastUpdatedChanged();
    rebuildPeqListText();
}

// ---------------------------------------------------------------------------
// Q1 async bridge
// ---------------------------------------------------------------------------

quint64 Backend::q1Command(const QString &requestJson, quint64 expectedGeneration)
{
    // Q1-07 High-1: extract the command name for signal routing and inject
    // `expected_generation` into the JSON args (when the caller provided a
    // nonzero generation) so Rust can enforce the mandatory stale guard.
    // Rust remains the only authority on validity; malformed JSON passes
    // through untouched and is refused there.
    QString commandName;
    QString effectiveRequest = requestJson;
    const QJsonDocument doc = QJsonDocument::fromJson(requestJson.toUtf8());
    if (doc.isObject()) {
        QJsonObject root = doc.object();
        commandName = root.value(QStringLiteral("command")).toString();
        if (expectedGeneration != 0) {
            QJsonObject args = root.value(QStringLiteral("args")).toObject();
            args.insert(QStringLiteral("expected_generation"),
                        static_cast<double>(expectedGeneration));
            root.insert(QStringLiteral("args"), args);
            effectiveRequest =
                QString::fromUtf8(QJsonDocument(root).toJson(QJsonDocument::Compact));
        }
    }

    const quint64 id = ++m_q1RequestSeq;
    m_q1OutstandingId = id; // supersedes any previous outstanding request
    m_q1OutstandingGen = expectedGeneration;
    m_q1Busy = true;
    // State-changing commands are followed by a state read on the worker
    // so the GUI republishes one coherent document; pure queries pair the
    // same way (the pair reply carries the query result, and the extra
    // state read is harmless and keeps everything coherent).
    QMetaObject::invokeMethod(m_worker, "runQ1CommandAndState", Qt::QueuedConnection,
                              Q_ARG(quint64, id), Q_ARG(quint64, expectedGeneration),
                              Q_ARG(QString, commandName), Q_ARG(QString, effectiveRequest));
    return id;
}

quint64 Backend::requestQ1State(quint64 expectedGeneration)
{
    const quint64 id = ++m_q1RequestSeq;
    m_q1OutstandingId = id;
    m_q1OutstandingGen = expectedGeneration;
    m_q1Busy = true;
    QMetaObject::invokeMethod(m_worker, "runQ1State", Qt::QueuedConnection, Q_ARG(quint64, id),
                              Q_ARG(quint64, expectedGeneration));
    return id;
}

quint64 Backend::requestBlockedApply()
{
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("apply_to_device")},
                              {QStringLiteral("args"), QJsonObject()}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)), 0);
}

quint64 Backend::setPeqBand(const QString &channelLabel, int band, double freqHz, double gainDb,
                            double bandwidthOctaves, quint64 expectedGeneration)
{
    QJsonObject args{{QStringLiteral("channel"), channelLabel},
                     {QStringLiteral("band"), band},
                     {QStringLiteral("freq_hz"), qRound(freqHz)},
                     {QStringLiteral("gain_db"), gainDb},
                     {QStringLiteral("bandwidth_octaves"), bandwidthOctaves}};
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("set_peq_band")},
                              {QStringLiteral("args"), args}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)),
                     expectedGeneration);
}

quint64 Backend::setOutput(const QString &channelLabel, bool enabled, bool inverted, double gainDb,
                           quint64 expectedGeneration)
{
    QJsonObject args{{QStringLiteral("channel"), channelLabel},
                     {QStringLiteral("enabled"), enabled},
                     {QStringLiteral("polarity_inverted"), inverted},
                     {QStringLiteral("gain_db"), gainDb}};
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("set_output")},
                              {QStringLiteral("args"), args}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)),
                     expectedGeneration);
}

quint64 Backend::setDelayRawProvisional(const QString &channelLabel, int delayRaw,
                                        quint64 expectedGeneration)
{
    QJsonObject args{{QStringLiteral("channel"), channelLabel},
                     {QStringLiteral("delay_raw"), delayRaw},
                     {QStringLiteral("provisional"), true}};
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("set_delay_raw")},
                              {QStringLiteral("args"), args}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)),
                     expectedGeneration);
}

quint64 Backend::setCrossover(const QString &channelLabel, int hpfHz, int lpfHz,
                              quint64 expectedGeneration)
{
    QJsonObject args{{QStringLiteral("channel"), channelLabel},
                     {QStringLiteral("hpf_freq_hz"), hpfHz},
                     {QStringLiteral("lpf_freq_hz"), lpfHz}};
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("set_crossover_freq")},
                              {QStringLiteral("args"), args}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)),
                     expectedGeneration);
}

quint64 Backend::setRoutingLane(const QString &channelLabel, int lane, int value,
                                quint64 expectedGeneration)
{
    QJsonObject args{{QStringLiteral("channel"), channelLabel},
                     {QStringLiteral("lane"), lane},
                     {QStringLiteral("value"), value}};
    const QJsonObject request{{QStringLiteral("command"), QStringLiteral("set_routing_lane")},
                              {QStringLiteral("args"), args}};
    return q1Command(QString::fromUtf8(QJsonDocument(request).toJson(QJsonDocument::Compact)),
                     expectedGeneration);
}

void Backend::setDemoSourceLabel(const QString &label)
{
    if (m_demoSourceLabel == label)
        return;
    m_demoSourceLabel = label;
    emit demoSourceLabelChanged();
}

bool Backend::onQ1WorkerResult(quint64 requestId, quint64 expectedGeneration, const QString &kind,
                               const QString &command, const QString &jsonText, bool isNull)
{
    // Q1-07 High-1 generation guard: only the currently outstanding
    // request may report anything at all. A reply whose id no longer
    // matches (reconnect/transport switch/supersede) is dropped whole.
    if (requestId != m_q1OutstandingId)
        return false;
    // A request based on an older generation than the one currently
    // displayed still COMPLETES and is reported (so callers never hang
    // and a Rust E_STALE_GENERATION refusal is visible), but it must
    // never publish state onto the newer session: publishing is
    // suppressed here and in the paired-state lambda.
    const bool staleGeneration = expectedGeneration != 0 && m_q1Generation != 0
        && expectedGeneration != m_q1Generation;
    m_q1OutstandingId = 0;
    m_q1Busy = false;
    m_lastCompletedRequestId = requestId;

    if (isNull || jsonText.isNull()) {
        setLastError(QStringLiteral("E_BRIDGE_NULL"), QStringLiteral("Q1 bridge returned no data (NULL)."));
        emit q1CommandFinished(requestId, command, false, m_lastErrorCode, m_lastErrorMessage,
                               QString());
        emit requestCompleted();
        return false;
    }

    const QJsonDocument doc = QJsonDocument::fromJson(jsonText.toUtf8());
    if (!doc.isObject()) {
        setLastError(QStringLiteral("E_BRIDGE_INVALID_JSON"),
                     QStringLiteral("Q1 bridge returned invalid JSON."));
        emit q1CommandFinished(requestId, command, false, m_lastErrorCode, m_lastErrorMessage,
                               QString());
        emit requestCompleted();
        return false;
    }
    const QJsonObject obj = doc.object();
    // The H1 export document is a data document (status/blocks), not an
    // ok-envelope: `ok` absent + status present counts as success; a
    // nested error object still counts as failure.
    const bool isExportDoc = obj.contains(QStringLiteral("status"))
        && obj.contains(QStringLiteral("blocks"));
    const bool ok = obj.value(QStringLiteral("ok")).toBool(false)
        || (isExportDoc && !obj.value(QStringLiteral("error")).isObject());
    const QString replyCommand = obj.value(QStringLiteral("command")).toString(command);
    const QJsonObject errorObj = obj.value(QStringLiteral("error")).toObject();
    const QString errorCode = stringOr(errorObj, QStringLiteral("code"));
    const QString errorMessage = stringOr(errorObj, QStringLiteral("message"));

    if (ok) {
        setLastError(QString(), QString());
    } else {
        setLastError(errorCode.isEmpty() ? QStringLiteral("E_Q1_ERROR") : errorCode,
                     errorMessage.isEmpty() ? QStringLiteral("Q1 command failed.") : errorMessage);
    }

    // Stale-generation request: Rust normally already refused the edit
    // with E_STALE_GENERATION; if a reply nevertheless claims success, the
    // generation mismatch wins — report it as stale and publish nothing.
    const bool effectiveOk = ok && !staleGeneration;
    QString effectiveCode = errorCode;
    QString effectiveMessage = errorMessage;
    if (staleGeneration && ok) {
        effectiveCode = QStringLiteral("E_STALE_GENERATION");
        effectiveMessage =
            QStringLiteral("stale generation: reply dropped without publishing (re-read state first)");
        setLastError(effectiveCode, effectiveMessage);
    }

    // A `get_state` reply (or a state-shaped reply) publishes the state
    // document directly; command replies publish via the paired state
    // read in the constructor's pair lambda. Stale replies publish
    // nothing in either path.
    if (!staleGeneration
        && (kind == QLatin1String("state") || replyCommand == QLatin1String("get_state")
            || replyCommand == QLatin1String("state")))
        publishQ1State(obj, jsonText);

    emit q1CommandFinished(requestId, replyCommand, effectiveOk, effectiveCode,
                           effectiveMessage, jsonText);
    emit requestCompleted();

    if (effectiveOk && !m_statusMessage.isEmpty())
        setStatusMessage(m_statusMessage); // no-op; keeps ordering observable
    return !staleGeneration;
}

void Backend::publishQ1State(const QJsonObject &doc, const QString &rawJson)
{
    // Generation coherence: drop a state document older than the one we
    // already show (can only happen with racing worker replies).
    const double genD = doc.value(QStringLiteral("snapshot_generation")).toDouble(-1.0);
    const quint64 gen = genD >= 0 ? static_cast<quint64>(genD) : 0;
    // Q1-07 L2 (single guard): any document older than the displayed
    // generation is dropped — including gen-0 documents once a real
    // generation is showing. Equal/newer generations publish.
    if (!m_q1StateJson.isEmpty() && gen < m_q1Generation)
        return;

    m_q1StateJson = rawJson;
    m_q1Generation = gen;

    const QJsonObject draft = doc.value(QStringLiteral("draft")).toObject();
    m_draftPresent = draft.value(QStringLiteral("present")).toBool(false);
    m_draftGeneration = m_draftPresent
        ? static_cast<quint64>(draft.value(QStringLiteral("source_snapshot_generation")).toDouble(0))
        : 0;
    m_dirtyCount = static_cast<int>(numberOr(doc, {QStringLiteral("dirty_count")}, 0));
    if (m_dirtyCount == 0 && m_draftPresent)
        m_dirtyCount = static_cast<int>(
            numberOr(draft, {QStringLiteral("dirty_count")}, 0));
    m_draftOrigin = stringOr(draft, QStringLiteral("origin"));
    const QJsonObject history = draft.value(QStringLiteral("history")).toObject();
    m_undoDepth = static_cast<int>(numberOr(history, {QStringLiteral("undo_depth")}, 0));
    m_redoDepth = static_cast<int>(numberOr(history, {QStringLiteral("redo_depth")}, 0));

    const QJsonValue caps = doc.value(QStringLiteral("capabilities"));
    if (caps.isObject())
        m_capabilitiesJson = QString::fromUtf8(
            QJsonDocument(caps.toObject()).toJson(QJsonDocument::Compact));

    // Keep quick identity properties coherent with the Q1 document when
    // it carries connection info (firmware never clobbered with empty).
    const QJsonObject conn = doc.value(QStringLiteral("connection")).toObject();
    const QString fw = stringOr(conn, QStringLiteral("firmware"));
    if (!fw.isEmpty() && fw != m_firmware) {
        m_firmware = fw;
        emit firmwareChanged();
    }
    emit q1StateChanged();
}
