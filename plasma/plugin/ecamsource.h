#pragma once

#include "ecam.h"

#include <QDBusConnection>
#include <QDBusServiceWatcher>
#include <QObject>
#include <QStringList>
#include <QTimer>
#include <QVariantMap>

#include <memory>

// The one engine shared by the wallpapers of all screens, plus the facts that
// come over D-Bus. Qt's D-Bus client is already loaded in plasmashell.
class EcamSource : public QObject
{
    Q_OBJECT

public:
    static std::shared_ptr<EcamSource> instance();
    ~EcamSource() override;

    const EcamEngine *engine() const
    {
        return m_engine;
    }
    void addRunning(int delta);

Q_SIGNALS:
    void changed();

private Q_SLOTS:
    void profileChanged(const QString &interface, const QVariantMap &properties, const QStringList &invalidated);

private:
    EcamSource();
    void readProfile();
    void readFanLevel();
    void readFailedUnits(const QDBusConnection &bus, QStringList *units);

    EcamEngine *m_engine = nullptr;
    int m_running = 0;
    QTimer m_unitTimer;
    QTimer m_fanTimer;
    QDBusServiceWatcher m_fanWatcher;
    QStringList m_systemUnits;
    QStringList m_userUnits;
};
