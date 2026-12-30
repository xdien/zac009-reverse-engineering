// See backend.h. Blocking Rust bridge calls run only on the worker thread.
#include "backend.h"

#include "zac_q0_bridge.h"

#include <QClipboard>
#include <QDateTime>
#include <QGuiApplication>
#include <QJsonArray>
#include <QStringList>
#include <QJsonDocument>
#include <QJsonObject>
#include <QThread>

// Runs on the worker thread: performs one blocking bridge call and returns
// its JSON text (empty + isNull when the bridge returned NULL).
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
        } else { // ListDevices
            text = take(zac_q0_list_devices());
        }
        const bool isNull = text.isNull();
        emit result(kind, generation, text, isNull);
    }

signals:
    void result(int kind, quint64 generation, const QString &jsonText, bool isNull);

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
} // namespace

Backend::Backend(QObject *parent) : QObject(parent)
{
    zac_q0_init();
    m_thread = new QThread(this);
    m_thread->setObjectName(QStringLiteral("zac-bridge-worker"));
    m_worker = new BackendWorker();
    m_worker->moveToThread(m_thread);
    connect(m_worker, &BackendWorker::result, this, &Backend::onWorkerResult, Qt::QueuedConnection);
    connect(m_thread, &QThread::finished, m_worker, &QObject::deleteLater);
    m_thread->start();
}

Backend::~Backend()
{
    // Invalidate any in-flight/late result, then stop the worker. The
    // worker only runs bounded bridge calls; quit() lets a queued call
    // finish before the thread exits, so no use-after-free is possible.
    ++m_generation;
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

void Backend::requestConnect()
{
    const QString request = QStringLiteral("{\"mode\":\"%1\"}").arg(m_selectedMode);
    requestConnectJson(request);
}

void Backend::requestConnectJson(const QString &requestJson)
{
    // A new connect invalidates everything from the previous session, even
    // before the bridge call returns.
    clearDisplayedState(QStringLiteral("Connecting…"));
    dispatch(TaskKind::Connect, requestJson);
}

void Backend::requestDisconnect()
{
    // Clear instantly (GUI thread); the bridge disconnect follows on the
    // worker and any older in-flight result is generation-dropped.
    m_generation++;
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
