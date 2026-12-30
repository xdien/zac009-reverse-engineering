// ZAC Studio Q1 — Qt 6 / QML tuning workstation entry point.
//
// Default state is disconnected: nothing auto-connects. The optional
// ZAC_QT_SMOKE_AUTOCONNECT=simulator|real environment variable (and the
// ZAC_QT_SMOKE_VIEW=<tab> / ZAC_QT_SMOKE_SIZE variables) exist only for
// automated software-render screenshot smoke; see README.md.
#include "backend.h"

#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QQuickStyle>
#include <QTimer>

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("ZAC Studio (Qt/QML, Q1)"));
    app.setOrganizationName(QStringLiteral("ZAC Studio"));

    // Basic style is fully software-render friendly (no GPU-only effects).
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    Backend backend;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeView"),
                                             qEnvironmentVariable("ZAC_QT_SMOKE_VIEW"));
    // Screenshot-smoke scenario driver (Q1-03b): ZAC_QT_SMOKE_SCENARIO runs a
    // real sequenced DEMO workflow in QML (ta / presets / measurement /
    // tuning-h6) under the isolated smoke HOME; ZAC_QT_SMOKE_CHANNEL selects
    // the channel before capture. Never set in normal launches.
    engine.rootContext()->setContextProperty(QStringLiteral("smokeScenarioCtx"),
                                             qEnvironmentVariable("ZAC_QT_SMOKE_SCENARIO"));
    engine.rootContext()->setContextProperty(QStringLiteral("smokeChannelCtx"),
                                             qEnvironmentVariable("ZAC_QT_SMOKE_CHANNEL"));
    engine.load(QUrl(QStringLiteral("qrc:/qml/Main.qml")));
    if (engine.rootObjects().isEmpty())
        return 1;

    // Optional smoke-only window size (screenshots): ZAC_QT_SMOKE_SIZE=1440x900
    if (const QString size = qEnvironmentVariable("ZAC_QT_SMOKE_SIZE");
        size.contains(QLatin1Char('x'))) {
        const QStringList parts = size.split(QLatin1Char('x'));
        if (parts.size() == 2) {
            if (auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().value(0))) {
                win->setWidth(parts.at(0).toInt());
                win->setHeight(parts.at(1).toInt());
            }
        }
    }

    // Optional smoke-only mock-real label: when ZAC_QT_SMOKE_DEMO_LABEL is
    // set (e.g. "1"), the UI shows "REAL MODE — FIXTURE DEMO, NOT HARDWARE"
    // (a literal value is used verbatim) for offline REAL-mode captures.
    // Never default, never hardware.
    const QString demoLabelRaw = qEnvironmentVariable("ZAC_QT_SMOKE_DEMO_LABEL");
    const QString demoLabel = (demoLabelRaw == QLatin1String("1") || demoLabelRaw.isEmpty())
        ? (demoLabelRaw.isEmpty() ? QString() : QStringLiteral("REAL MODE — FIXTURE DEMO, NOT HARDWARE"))
        : demoLabelRaw;
    if (!demoLabel.isEmpty())
        backend.setDemoSourceLabel(demoLabel);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeDemoLabel"), demoLabel);

    // Optional smoke-only auto-connect (default: stay disconnected). The
    // screenshot driver sets these env vars; normal launches never do.
    const QString smokeMode = qEnvironmentVariable("ZAC_QT_SMOKE_AUTOCONNECT");
    if (smokeMode == QLatin1String("simulator") || smokeMode == QLatin1String("real")) {
        backend.setSelectedMode(smokeMode);
        QTimer::singleShot(300, &backend, [&backend]() { backend.requestConnect(); });
    }

    return app.exec();
}
