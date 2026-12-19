#include "ecamsource.h"

#include <QDBusArgument>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

using namespace Qt::StringLiterals;

static const QString s_profiles = u"org.freedesktop.UPower.PowerProfiles"_s;
static const QString s_profilesPath = u"/org/freedesktop/UPower/PowerProfiles"_s;
static const QString s_properties = u"org.freedesktop.DBus.Properties"_s;
static const QString s_pavfan = u"org.pavfan.Daemon1"_s;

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

    // systemd does not announce changes to its list of failed units, so ask.
    m_unitTimer.setInterval(30'000);
    m_unitTimer.setTimerType(Qt::VeryCoarseTimer);
    connect(&m_unitTimer, &QTimer::timeout, this, [this] {
        readFailedUnits(QDBusConnection::systemBus(), &m_systemUnits);
        readFailedUnits(QDBusConnection::sessionBus(), &m_userUnits);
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
        m_unitTimer.start();
        readFanLevel();
    } else {
        m_unitTimer.stop();
        m_fanTimer.stop();
    }
    ecam_set_running(m_engine, now);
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
