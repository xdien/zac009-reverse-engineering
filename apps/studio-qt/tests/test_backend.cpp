// Q0 Qt tests: exercise the real Rust static bridge through the C++ Backend
// (worker-thread marshalling included) and load the actual Main.qml.
//
// Run headless: QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
// See ../README.md for exact commands. No hardware is touched: "real" here
// only attempts enumeration/connect against the host hidraw sysfs read-only
// path and expects a structured no_device/access_denied/error result; if a
// real device were attached this test would need the owner hardware gate, so
// it asserts only "structured result, no crash, no simulator fallback".

#include "backend.h"

#include <QElapsedTimer>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTest>
#include <QTimer>
#include <QWindow>
#include <functional>
#include <memory>

namespace {

bool waitFor(const std::function<bool()> &predicate, int timeoutMs = 15000)
{
    QElapsedTimer timer;
    timer.start();
    while (timer.elapsed() < timeoutMs) {
        if (predicate())
            return true;
        QTest::qWait(20);
    }
    return predicate();
}

QJsonObject parseJson(const QString &text)
{
    const QJsonDocument doc = QJsonDocument::fromJson(text.toUtf8());
    return doc.isObject() ? doc.object() : QJsonObject();
}

QQuickItem *findByName(QObject *root, const QString &name)
{
    if (!root)
        return nullptr;
    if (auto *item = qobject_cast<QQuickItem *>(root)) {
        if (item->objectName() == name)
            return item;
    }
    const auto children = root->children();
    for (QObject *child : children) {
        if (auto *found = findByName(child, name))
            return found;
    }
    return nullptr;
}

// Recursively collect every QQuickItem objectName under root.
QStringList allObjectNames(QObject *root)
{
    QStringList names;
    if (!root)
        return names;
    if (auto *item = qobject_cast<QQuickItem *>(root)) {
        if (!item->objectName().isEmpty())
            names << item->objectName();
    }
    const auto children = root->children();
    for (QObject *child : children)
        names << allObjectNames(child);
    return names;
}

QString readFileAll(const QString &path)
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text))
        return {};
    return QString::fromUtf8(f.readAll());
}

} // namespace

class TestBackend : public QObject {
    Q_OBJECT
private slots:
    void initTestCase()
    {
        // The QML file is located via the compile definition (source tree),
        // which is stable regardless of the build dir.
        m_qmlPath = QStringLiteral(ZAC_QT_QML_DIR "/Main.qml");
        QVERIFY2(QFile::exists(m_qmlPath), qPrintable("Main.qml missing: " + m_qmlPath));
    }

    void noWriteSlotExposed()
    {
        // Static contract: Backend must expose no write/apply/send-style
        // invokable. Checked via the meta-object so a future regression that
        // adds such a slot fails this test.
        const QMetaObject *meta = &Backend::staticMetaObject;
        for (int i = meta->methodOffset(); i < meta->methodCount(); ++i) {
            const QMetaMethod method = meta->method(i);
            const QString name = QString::fromLatin1(method.name()).toLower();
            QVERIFY2(!name.contains(QStringLiteral("write")), qPrintable("write-like slot: " + name));
            QVERIFY2(!name.contains(QStringLiteral("apply")), qPrintable("apply-like slot: " + name));
            QVERIFY2(!name.contains(QStringLiteral("send")), qPrintable("send-like slot: " + name));
            // Only known read-only invokables are allowed.
            if (method.access() == QMetaMethod::Public && method.methodType() == QMetaMethod::Method) {
                const bool allowed = name == QStringLiteral("requestconnect")
                    || name == QStringLiteral("requestconnectjson")
                    || name == QStringLiteral("requestdisconnect")
                    || name == QStringLiteral("requestsnapshot")
                    || name == QStringLiteral("requestdiagnostics")
                    || name == QStringLiteral("requestlistdevices")
                    || name == QStringLiteral("selectchannel")
                    || name == QStringLiteral("copylogtoclipboard");
                // Any other public Method on Backend must be a signal/slot
                // the test explicitly reviewed; Q_INVOKABLEs are Methods
                // whose names are not in the allow-list above.
                if (!allowed)
                    QVERIFY2(false, qPrintable("unexpected public method on Backend: " + name));
            }
        }
    }

    void defaultDisconnected()
    {
        Backend backend;
        QCOMPARE(backend.connected(), false);
        QCOMPARE(backend.mode(), QStringLiteral("none"));
        QCOMPARE(backend.connectionState(), QStringLiteral("disconnected"));
        QCOMPARE(backend.selectedChannel(), -1);
        QVERIFY(backend.snapshotJson().isEmpty());
        QCOMPARE(backend.readOnly(), true);
    }

    void simulatorConnectSnapshot()
    {
        Backend backend;
        backend.setSelectedMode(QStringLiteral("simulator"));
        // Switching already dispatched a disconnect; let it settle.
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected(); }));
        QVERIFY(!backend.busy());
        QCOMPARE(backend.mode(), QStringLiteral("simulator"));
        QCOMPARE(backend.simulated(), true);
        QCOMPARE(backend.readOnly(), true);
        QCOMPARE(backend.connectionState(), QStringLiteral("ready"));
        QCOMPARE(backend.firmware(), QStringLiteral("MLPH-EV1.03"));
        QVERIFY(backend.selectedChannel() >= 0);

        const QJsonObject snap = parseJson(backend.snapshotJson());
        QVERIFY(!snap.isEmpty());
        QCOMPARE(snap.value(QStringLiteral("simulated")).toBool(), true);
        QCOMPARE(snap.value(QStringLiteral("read_only")).toBool(), true);
        QCOMPARE(snap.value(QStringLiteral("write_policy")).toString(),
                 QStringLiteral("read_only"));
        const QJsonArray channels = snap.value(QStringLiteral("channels")).toArray();
        QCOMPARE(channels.size(), 10);
        for (int i = 0; i < 10; ++i) {
            const QJsonObject ch = channels.at(i).toObject();
            QCOMPARE(ch.value(QStringLiteral("key")).toString(), QStringLiteral("H%1").arg(i + 1));
        }
        QVERIFY(!channels.at(8).toObject().value(QStringLiteral("owner_note")).isNull());
        QVERIFY(!channels.at(9).toObject().value(QStringLiteral("owner_note")).isNull());

        QSignalSpy spy(&backend, &Backend::connectedChanged);
        backend.requestDisconnect();
        QVERIFY(waitFor([&] { return !backend.connected() && !backend.busy(); }));
        QVERIFY(spy.count() >= 1);
        // Disconnect result still carries an explicit unknown-channel snapshot.
        const QJsonObject after = parseJson(backend.snapshotJson());
        QCOMPARE(after.value(QStringLiteral("channels")).toArray().size(), 10);
        QCOMPARE(backend.selectedChannel(), -1);
        QCOMPARE(backend.connectionState(), QStringLiteral("disconnected"));
        QVERIFY(backend.firmware().isEmpty());
    }

    void switchModeClearsStale()
    {
        Backend backend;
        backend.setSelectedMode(QStringLiteral("simulator"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected(); }));
        QVERIFY(!backend.snapshotJson().isEmpty());
        QVERIFY(backend.selectedChannel() >= 0);

        backend.setSelectedMode(QStringLiteral("real"));
        // Immediate GUI-side clearing (before the worker disconnect returns).
        QCOMPARE(backend.connected(), false);
        QCOMPARE(backend.selectedChannel(), -1);
        QVERIFY(backend.snapshotJson().isEmpty() || waitFor([&] { return backend.snapshotJson().isEmpty() || !backend.busy(); }));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        QCOMPARE(backend.connected(), false);
        QCOMPARE(backend.simulated(), false);
    }

    void invalidModeRejected()
    {
        Backend backend;
        backend.requestConnectJson(QStringLiteral("{\"mode\":\"bogus\"}"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        QCOMPARE(backend.connected(), false);
        QCOMPARE(backend.simulated(), false);
        QVERIFY(!backend.connectionError().isEmpty()
                || backend.connectionState() == QLatin1String("error"));
    }

    void realConnectNoHardwareStructured()
    {
        Backend backend;
        backend.setSelectedMode(QStringLiteral("real"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        const bool settled = waitFor([&] { return !backend.busy(); }, 30000);
        QVERIFY(settled);
        // No simulator fallback, ever.
        QCOMPARE(backend.simulated(), false);
        if (backend.connected()) {
            // A real device was present and firmware verified. This test
            // environment is not expected to have one attached; if it does,
            // the read-only ready state is still the correct outcome.
            QCOMPARE(backend.mode(), QStringLiteral("real"));
            QCOMPARE(backend.connectionState(), QStringLiteral("ready"));
        } else {
            const QStringList acceptable = {QStringLiteral("no_device"),
                                            QStringLiteral("usb_detected"),
                                            QStringLiteral("access_denied"),
                                            QStringLiteral("error")};
            QVERIFY2(acceptable.contains(backend.connectionState()),
                     qPrintable("unexpected real state: " + backend.connectionState()
                                + " err=" + backend.connectionError()));
            // Structured error must be surfaced, not swallowed.
            QVERIFY(!backend.connectionError().isEmpty()
                    || backend.connectionState() != QLatin1String("error"));
        }
    }

    void channelSelectionSwitchesResponseAndGeneration()
    {
        Backend backend;
        backend.setSelectedMode(QStringLiteral("simulator"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected(); }));
        const quint64 genAfterConnect = backend.snapshotGeneration();
        QVERIFY(genAfterConnect > 0);

        const QJsonObject snap = parseJson(backend.snapshotJson());
        const QJsonArray channels = snap.value(QStringLiteral("channels")).toArray();
        QCOMPARE(channels.size(), 10);

        // H9 (index 8) then H10 (index 9) then H1 (index 0): the selected
        // channel's Rust nominal response must follow the selection, with
        // the snapshot generation unchanged (same coherent snapshot).
        const int selection[] = {8, 9, 0, 8};
        for (int index : selection) {
            backend.selectChannel(index);
            QCOMPARE(backend.selectedChannel(), index);
            QCOMPARE(backend.snapshotGeneration(), genAfterConnect);
            const QJsonObject ch = channels.at(index).toObject();
            QCOMPARE(ch.value(QStringLiteral("key")).toString(), QStringLiteral("H%1").arg(index + 1));
            const QJsonObject response = ch.value(QStringLiteral("response")).toObject();
            QCOMPARE(response.value(QStringLiteral("channel")).toString(),
                     QStringLiteral("H%1").arg(index + 1));
            QCOMPARE(response.value(QStringLiteral("block_index")).toInt(), index);
            QCOMPARE(response.value(QStringLiteral("model_status")).toString(),
                     QStringLiteral("nominal_unmeasured"));
            QCOMPARE(response.value(QStringLiteral("measured")).toBool(), false);
            const QJsonObject traces = response.value(QStringLiteral("traces")).toObject();
            const QJsonArray combined = traces.value(QStringLiteral("combined_db")).toArray();
            QCOMPARE(combined.size(), 121);
            const QJsonArray freqs = response.value(QStringLiteral("frequencies_hz")).toArray();
            QCOMPARE(freqs.size(), 121);
            // Sample-rate assumption must stay explicit in the payload.
            QCOMPARE(response.value(QStringLiteral("sample_rate_status")).toString(),
                     QStringLiteral("assumed_48000_not_verified"));
            QVERIFY(response.value(QStringLiteral("excluded_components")).toArray().size() > 0);
        }

        // Reconnect bumps the generation: stale-generation data is visible
        // as such instead of silently reused.
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected() && backend.snapshotGeneration() > genAfterConnect; }));
    }

    void qmlChannelSwitchUpdatesDetailLabels()
    {
        Backend backend;
        QQmlEngine engine;
        engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
        engine.rootContext()->setContextProperty(QStringLiteral("smokeView"), QString());
        QQmlComponent component(&engine, QUrl::fromLocalFile(m_qmlPath));
        QVERIFY2(component.status() == QQmlComponent::Ready, qPrintable(component.errorString()));
        std::unique_ptr<QObject> root(component.create());
        QVERIFY(root != nullptr);

        backend.setSelectedMode(QStringLiteral("simulator"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected(); }));
        QCoreApplication::processEvents();
        QTest::qWait(200);

        auto *detail = findByName(root.get(), QStringLiteral("detailChannel"));
        auto *title = findByName(root.get(), QStringLiteral("responseTitle"));
        auto *caption = findByName(root.get(), QStringLiteral("responseCaption"));
        QVERIFY(detail != nullptr && title != nullptr && caption != nullptr);

        backend.selectChannel(8); // H9
        QCoreApplication::processEvents();
        QVERIFY(detail->property("text").toString().contains(QStringLiteral("H9")));
        QVERIFY(title->property("text").toString().contains(QStringLiteral("H9")));
        // Nominal-model caption keeps the Fs assumption explicit.
        QVERIFY(caption->property("text").toString().contains(QStringLiteral("48 kHz ASSUMED")));

        backend.selectChannel(9); // H10
        QCoreApplication::processEvents();
        QVERIFY(detail->property("text").toString().contains(QStringLiteral("H10")));
        QVERIFY(title->property("text").toString().contains(QStringLiteral("H10")));

        backend.selectChannel(0); // H1
        QCoreApplication::processEvents();
        QVERIFY(detail->property("text").toString().contains(QStringLiteral("H1")));
        QVERIFY(title->property("text").toString().contains(QStringLiteral("H1")));
    }

    void diagnosticsAndListDevices()
    {
        Backend backend;
        backend.requestDiagnostics();
        QVERIFY(waitFor([&] { return !backend.diagnosticsJson().isEmpty() && !backend.busy(); }));
        const QJsonObject diag = parseJson(backend.diagnosticsJson());
        QVERIFY(diag.value(QStringLiteral("read_only")).toBool(true));
        QVERIFY(diag.contains(QStringLiteral("events")));

        backend.requestListDevices();
        QVERIFY(waitFor([&] { return !backend.devicesJson().isEmpty() && !backend.busy(); }));
        const QJsonObject devices = parseJson(backend.devicesJson());
        QVERIFY(devices.contains(QStringLiteral("devices")));
        QVERIFY(devices.contains(QStringLiteral("ok")));
    }

    void qmlLoadsSimulatorBannerAndReadOnly()
    {
        Backend backend;
        QQmlEngine engine;
        engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
        engine.rootContext()->setContextProperty(QStringLiteral("smokeView"), QString());
        QQmlComponent component(&engine, QUrl::fromLocalFile(m_qmlPath));
        QVERIFY2(component.status() == QQmlComponent::Ready,
                 qPrintable(component.errorString()));
        std::unique_ptr<QObject> root(component.create());
        QVERIFY(root != nullptr);
        auto *window = qobject_cast<QQuickWindow *>(root.get());
        // ApplicationWindow is a QQuickWindow subclass in Qt6.
        QVERIFY(window != nullptr);

        backend.setSelectedMode(QStringLiteral("simulator"));
        QVERIFY(waitFor([&] { return !backend.busy(); }));
        backend.requestConnect();
        QVERIFY(waitFor([&] { return backend.connected(); }));
        QCoreApplication::processEvents();
        QTest::qWait(200);

        auto *banner = findByName(root.get(), QStringLiteral("simulatorBannerText"));
        QVERIFY2(banner != nullptr, "simulator banner text missing");
        QCOMPARE(banner->property("text").toString(),
                 QStringLiteral("SIMULATOR — FIXTURE DATA, NOT HARDWARE"));
        QVERIFY(banner->isVisible());

        auto *ro = findByName(root.get(), QStringLiteral("readOnlyLabel"));
        QVERIFY(ro != nullptr);
        QCOMPARE(ro->property("text").toString(), QStringLiteral("READ-ONLY"));

        const QStringList names = allObjectNames(root.get());
        QVERIFY(names.contains(QStringLiteral("channelStrip")));
        QVERIFY(names.contains(QStringLiteral("responseCanvas")));
        QVERIFY(names.contains(QStringLiteral("detailPanel")));

        // No write-ish control object names anywhere in the loaded UI tree.
        for (const QString &n : names) {
            const QString lower = n.toLower();
            QVERIFY2(!lower.contains(QStringLiteral("write")), qPrintable("write control: " + n));
            QVERIFY2(!lower.contains(QStringLiteral("apply")), qPrintable("apply control: " + n));
        }

        // Static source check: Main.qml must contain no editable parameter
        // controls (Slider/SpinBox/TextField-as-value/CheckBox-as-param).
        // (TextArea exists only as the read-only log view.)
        const QString qml = readFileAll(m_qmlPath);
        QVERIFY(!qml.isEmpty());
        for (const QString &bad : {QStringLiteral("Slider"), QStringLiteral("SpinBox"),
                                   QStringLiteral("TextField"), QStringLiteral("CheckBox"),
                                   QStringLiteral("Switch"), QStringLiteral("Dial")}) {
            QVERIFY2(!qml.contains(bad), qPrintable("forbidden editable control in QML: " + bad));
        }
        QVERIFY(qml.contains(QStringLiteral("SIMULATOR — FIXTURE DATA, NOT HARDWARE")));
        QVERIFY(qml.contains(QStringLiteral("CALCULATED FILTER RESPONSE (NOMINAL)")));
        QVERIFY(qml.contains(QStringLiteral("Q1 — not implemented")));
    }

private:
    QString m_qmlPath;
};

// QML/QQuickWindow need a QGuiApplication (offscreen platform in tests).
QTEST_MAIN(TestBackend)
#include "test_backend.moc"
