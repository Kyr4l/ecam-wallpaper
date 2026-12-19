#pragma once

#include "ecam.h"

#include <QDBusConnection>
#include <QDBusServiceWatcher>
#include <QDateTime>
#include <QObject>
#include <QStringList>
#include <QTimer>
#include <QVariantMap>

#include <memory>

class EcamDisplay;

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

    /// The wallpapers of all screens, without previews.
    void add(EcamDisplay *display);
    void remove(EcamDisplay *display);
    /// Lets one display count the notifications for all. Doing it on every
    /// screen would be a waste, and they could contradict each other.
    void electCounter();
    /// Brings a display and the others to the latest shared settings.
    void share(EcamDisplay *display);
    QVariantMap sharedSettings() const
    {
        return m_shared;
    }
    /// Has all displays look again, once control returns to the event loop.
    void tell();

    /// The units that Plasma is set to: 1 IEC, 2 JEDEC, 3 metric.
    int units() const
    {
        return m_units;
    }
    /// Looks whether that has changed.
    void readUnits();

Q_SIGNALS:
    void changed();
    void unitsChanged();

private Q_SLOTS:
    void profileChanged(const QString &interface, const QVariantMap &properties, const QStringList &invalidated);

private:
    EcamSource();
    void readProfile();
    void readFanLevel();
    void readFailedUnits(const QDBusConnection &bus, QStringList *units);

    EcamEngine *m_engine = nullptr;
    int m_running = 0;
    bool m_telling = false;
    int m_units = 0;
    /// The files that were read for that, with their age.
    QList<std::pair<QString, QDateTime>> m_unitFiles;
    QList<EcamDisplay *> m_displays;
    QVariantMap m_shared;
    /// Where they came from. Only compared, as it may be gone.
    const EcamDisplay *m_author = nullptr;
    QTimer m_unitTimer;
    QTimer m_fanTimer;
    QDBusServiceWatcher m_fanWatcher;
    QStringList m_systemUnits;
    QStringList m_userUnits;
};
