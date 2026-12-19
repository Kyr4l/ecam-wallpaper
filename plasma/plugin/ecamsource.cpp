#include "ecamsource.h"
#include "ecamdisplay.h"

#include <QDBusArgument>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QFileInfo>
#include <QSettings>
#include <QStandardPaths>

#include <algorithm>

using namespace Qt::StringLiterals;

static const QString s_profiles = u"org.freedesktop.UPower.PowerProfiles"_s;
static const QString s_profilesPath = u"/org/freedesktop/UPower/PowerProfiles"_s;
static const QString s_properties = u"org.freedesktop.DBus.Properties"_s;
static const QString s_pavfan = u"org.pavfan.Daemon1"_s;

static const QString s_sharing = u"SharedSettings"_s;
static const QString s_revision = u"SharedRevision"_s;
/// Settings that each screen keeps for itself, even if the others are shared:
/// the Layout tab and the page.
static const QStringList s_own{
    s_sharing,          u"Displays"_s,   u"Arrangement"_s,  u"SwapDisplays"_s, u"Size"_s,        u"ComponentSize"_s, u"PositionX"_s, u"PositionY"_s,
    u"Gap"_s,           u"MarginTop"_s,  u"BottomMargin"_s, u"MarginLeft"_s,   u"MarginRight"_s, u"Page"_s,          u"CyclePages"_s,
};

std::shared_ptr<EcamSource> EcamSource::instance()
{
    static std::weak_ptr<EcamSource> shared;
    auto source = shared.lock();
    if (!source) {
        source.reset(new EcamSource);
        shared = source;
    }
    return source;
}

EcamSource::EcamSource()
{
    m_engine = ecam_start(
        [](void *self) {
            // Emitted on the engine's thread; receivers get it queued on theirs.
            Q_EMIT static_cast<EcamSource *>(self)->changed();
        },
        this);

    QDBusConnection::systemBus().connect(s_profiles, s_profilesPath, s_properties, u"PropertiesChanged"_s, this,
                                         SLOT(profileChanged(QString, QVariantMap, QStringList)));

    readUnits();

    // systemd does not announce changes to its list of failed units, so ask.
    m_unitTimer.setInterval(30'000);
    m_unitTimer.setTimerType(Qt::VeryCoarseTimer);
    connect(&m_unitTimer, &QTimer::timeout, this, [this] {
        readFailedUnits(QDBusConnection::systemBus(), &m_systemUnits);
        readFailedUnits(QDBusConnection::sessionBus(), &m_userUnits);
        readUnits();
    });

    // HP's driver always reports 0 on some laptops; pavfan knows better. It is
    // only asked while it runs, so this costs nothing anywhere else.
    m_fanTimer.setInterval(5'000);
    m_fanTimer.setTimerType(Qt::VeryCoarseTimer);
    connect(&m_fanTimer, &QTimer::timeout, this, &EcamSource::readFanLevel);
    m_fanWatcher.setConnection(QDBusConnection::systemBus());
    m_fanWatcher.addWatchedService(s_pavfan);
    connect(&m_fanWatcher, &QDBusServiceWatcher::serviceRegistered, this, &EcamSource::readFanLevel);
    connect(&m_fanWatcher, &QDBusServiceWatcher::serviceUnregistered, this, [this] {
        m_fanTimer.stop();
        ecam_set_fan_level(m_engine, 0, 0);
    });
}

EcamSource::~EcamSource()
{
    // Joins the thread, so no callback can arrive after this.
    ecam_stop(m_engine);
}

void EcamSource::readUnits()
{
    // The user's own file comes first, then those of the system.
    QList<std::pair<QString, QDateTime>> files;
    const QStringList paths = QStandardPaths::locateAll(QStandardPaths::GenericConfigLocation, u"kdeglobals"_s);
    for (const QString &path : paths) {
        files.append({path, QFileInfo(path).lastModified()});
    }
    if (m_units != 0 && files == m_unitFiles) {
        return;
    }
    m_unitFiles = files;
    // The same key as KFormat reads: 0 IEC, 1 JEDEC, 2 metric.
    int dialect = 0;
    for (const QString &path : paths) {
        const QVariant value = QSettings(path, QSettings::IniFormat).value(u"Locale/BinaryUnitDialect"_s);
        if (value.isValid()) {
            dialect = value.toInt();
            break;
        }
    }
    const int units = dialect >= 0 && dialect <= 2 ? dialect + 1 : 1;
    if (m_units != units) {
        m_units = units;
        ecam_set_units(m_engine, units);
        Q_EMIT unitsChanged();
        tell();
    }
}

void EcamSource::tell()
{
    if (!m_telling) {
        m_telling = true;
        QMetaObject::invokeMethod(
            this,
            [this] {
                m_telling = false;
                Q_EMIT changed();
            },
            Qt::QueuedConnection);
    }
}

void EcamSource::add(EcamDisplay *display)
{
    m_displays.append(display);
    electCounter();
}

void EcamSource::remove(EcamDisplay *display)
{
    m_displays.removeOne(display);
    electCounter();
}

void EcamSource::electCounter()
{
    const auto chosen = std::find_if(m_displays.cbegin(), m_displays.cend(), [](const EcamDisplay *d) {
        return d->wantsNotices();
    });
    if (chosen == m_displays.cend()) {
        ecam_set_notices(m_engine, 0, 0, 0, false);
    }
    for (auto it = m_displays.cbegin(); it != m_displays.cend(); ++it) {
        (*it)->setCountsNotices(it == chosen);
    }
}

void EcamSource::share(EcamDisplay *display)
{
    const auto shares = [](const EcamDisplay *d) {
        return d->settings().value(s_sharing, true).toBool();
    };
    const auto common = [](const EcamDisplay *d) {
        QVariantMap settings = d->settings();
        for (const QString &key : s_own) {
            settings.remove(key);
        }
        return settings;
    };
    if (!shares(display)) {
        return;
    }
    const QVariantMap settings = common(display);
    const qint64 revision = settings.value(s_revision).toLongLong();
    const qint64 known = m_shared.isEmpty() ? -1 : m_shared.value(s_revision).toLongLong();
    // Values may arrive one by one, so the rest of a change still counts.
    if (revision > known || (revision == known && revision > 0 && display == m_author && settings != m_shared)) {
        m_shared = settings;
        m_author = display;
        // A copy, as storing settings could end in anything.
        const auto displays = m_displays;
        for (EcamDisplay *other : displays) {
            if (other != display && shares(other) && other->settings().value(s_revision).toLongLong() <= revision && common(other) != m_shared
                && revision > 0) {
                Q_EMIT other->adopt(m_shared);
            }
        }
    } else if (revision < known) {
        Q_EMIT display->adopt(m_shared);
    }
}

void EcamSource::addRunning(int delta)
{
    const bool before = m_running > 0;
    m_running += delta;
    const bool now = m_running > 0;
    if (before == now) {
        return;
    }
    if (now) {
        readProfile();
        readFailedUnits(QDBusConnection::systemBus(), &m_systemUnits);
        readFailedUnits(QDBusConnection::sessionBus(), &m_userUnits);
        readUnits();
        m_unitTimer.start();
        readFanLevel();
    } else {
        m_unitTimer.stop();
        m_fanTimer.stop();
    }
}

void EcamSource::profileChanged(const QString &, const QVariantMap &properties, const QStringList &)
{
    const auto it = properties.constFind(u"ActiveProfile"_s);
    if (it != properties.constEnd()) {
        ecam_set_profile(m_engine, it->toString().toUtf8().constData());
    }
}

void EcamSource::readProfile()
{
    auto message = QDBusMessage::createMethodCall(s_profiles, s_profilesPath, s_properties, u"Get"_s);
    message << s_profiles << u"ActiveProfile"_s;
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::systemBus().asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        const QDBusPendingReply<QDBusVariant> reply = *watcher;
        if (reply.isValid()) {
            ecam_set_profile(m_engine, reply.value().variant().toString().toUtf8().constData());
        }
    });
}

void EcamSource::readFanLevel()
{
    auto message = QDBusMessage::createMethodCall(s_pavfan, u"/org/pavfan/Daemon1"_s, s_pavfan, u"GetStatus"_s);
    message.setAutoStartService(false);
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::systemBus().asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        const QDBusMessage reply = watcher->reply();
        // Field 4 is the level and field 7 its highest, in units of 100 RPM.
        const bool ok = reply.type() == QDBusMessage::ReplyMessage && reply.signature().startsWith(u"ssybyyyy");
        const uint level = ok ? reply.arguments().at(4).toUInt() : 0;
        const uint most = ok ? reply.arguments().at(7).toUInt() : 0;
        ecam_set_fan_level(m_engine, level * 100, most * 100);
        if (!ok || m_running <= 0) {
            m_fanTimer.stop();
        } else if (!m_fanTimer.isActive()) {
            m_fanTimer.start();
        }
    });
}

void EcamSource::readFailedUnits(const QDBusConnection &bus, QStringList *units)
{
    auto message = QDBusMessage::createMethodCall(u"org.freedesktop.systemd1"_s, u"/org/freedesktop/systemd1"_s,
                                                  u"org.freedesktop.systemd1.Manager"_s, u"ListUnitsFiltered"_s);
    message << QStringList{u"failed"_s};
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, units] {
        watcher->deleteLater();
        const QDBusMessage reply = watcher->reply();
        if (reply.type() != QDBusMessage::ReplyMessage || reply.arguments().isEmpty()) {
            return;
        }
        QStringList found;
        // a(ssssssouso): only the first field, the unit's name, matters here.
        const auto list = reply.arguments().constFirst().value<QDBusArgument>();
        list.beginArray();
        while (!list.atEnd()) {
            QString name;
            list.beginStructure();
            list >> name;
            list.endStructure();
            found << name;
        }
        list.endArray();
        if (found != *units) {
            *units = found;
            ecam_set_failed_units(m_engine, (m_systemUnits + m_userUnits).join(u'\n').toUtf8().constData());
        }
    });
}

#include "moc_ecamsource.cpp"
