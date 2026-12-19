#include "ecamdisplay.h"
#include "ecamtext.h"

#include <QFile>
#include <QGuiApplication>
#include <QQuickWindow>
#include <QSGGeometryNode>
#include <QSGVertexColorMaterial>
#include <QScreen>
#include <QStandardPaths>

#include <cstring>

static_assert(sizeof(EcamVertex) == sizeof(QSGGeometry::ColoredPoint2D));

// Parts of a picture; see `ecam_build`.
static constexpr uint32_t s_shapes = 1;
static constexpr uint32_t s_text = 2;

namespace
{
struct RootNode : QSGNode {
    QSGGeometryNode *shapes;
    EcamText *text;

    RootNode()
        : shapes(new QSGGeometryNode)
        , text(new EcamText)
    {
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 0, 0, QSGGeometry::UnsignedShortType);
        geometry->setDrawingMode(QSGGeometry::DrawTriangles);
        shapes->setGeometry(geometry);
        shapes->setMaterial(new QSGVertexColorMaterial);
        shapes->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
        appendChildNode(shapes);
        appendChildNode(text);
    }
};
}

EcamDisplay::EcamDisplay(QQuickItem *parent)
    : QQuickItem(parent)
    , m_source(EcamSource::instance())
{
    setFlag(ItemHasContents);
    connect(m_source.get(), &EcamSource::changed, this, &EcamDisplay::refresh, Qt::QueuedConnection);
    connect(m_source.get(), &EcamSource::changed, this, &EcamDisplay::updateNames, Qt::QueuedConnection);
    connect(m_source.get(), &EcamSource::unitsChanged, this, &EcamDisplay::plasmaUnitsChanged);
    connect(qGuiApp, &QGuiApplication::primaryScreenChanged, this, &EcamDisplay::updatePlace);
}

EcamDisplay::~EcamDisplay()
{
    m_source->remove(this);
    if (m_active) {
        m_source->addRunning(-1);
    }
    if (m_scene) {
        ecam_scene_free(m_source->engine(), m_scene);
        m_source->tell();
    }
}

void EcamDisplay::componentComplete()
{
    QQuickItem::componentComplete();
    if (m_source->engine()) {
        m_scene = ecam_scene_new(m_source->engine(), m_preview);
    }
    if (!m_preview) {
        m_source->add(this);
    } else {
        m_source->readUnits();
    }
    apply();
    updatePlace();
    updateNames();
}

void EcamDisplay::setSettings(const QVariantMap &settings)
{
    if (m_settings != settings) {
        m_settings = settings;
        Q_EMIT settingsChanged();
        // Applying the settings page changes many values in a row; wait for all.
        QMetaObject::invokeMethod(this, &EcamDisplay::apply, Qt::QueuedConnection);
    }
}

void EcamDisplay::apply()
{
    if (!m_scene) {
        return;
    }
    QByteArray text;
    for (auto it = m_settings.cbegin(); it != m_settings.cend(); ++it) {
        text += it.key().toUtf8() + '=' + it.value().toString().replace(u'\n', u' ').toUtf8() + '\n';
    }
    if (text != m_applied) {
        m_applied = text;
        ecam_configure(m_source->engine(), m_scene, text.constData());
        // It may also change what the others show.
        m_source->tell();
        if (!m_preview) {
            m_source->share(this);
        }
    }
}

void EcamDisplay::setStandsFor(QQuickItem *item)
{
    if (m_standsFor != item) {
        m_standsFor = item;
        Q_EMIT standsForChanged();
        updatePlace();
    }
}

/// Plasma's object for the desktop that an item belongs to. It numbers the
/// screens in the user's order; what Qt calls the primary screen is not always
/// the main one, for example after it was plugged in again.
static QObject *desktopOf(const QQuickItem *item)
{
    for (; item; item = item->parentItem()) {
        auto *desktop = item->property("plasmoid").value<QObject *>();
        if (desktop && desktop->property("screen").isValid()) {
            return desktop;
        }
    }
    return nullptr;
}

void EcamDisplay::updatePlace()
{
    if (!m_scene) {
        return;
    }
    const QQuickWindow *on = m_standsFor && m_standsFor->window() ? m_standsFor->window() : window();
    QScreen *screen = on ? on->screen() : nullptr;
    if (m_screen != screen) {
        if (m_screen) {
            disconnect(m_screen, nullptr, this, nullptr);
        }
        m_screen = screen;
        if (screen) {
            connect(screen, &QScreen::geometryChanged, this, &EcamDisplay::updatePlace);
        }
    }
    QObject *desktop = desktopOf(m_standsFor ? m_standsFor.data() : this);
    if (m_desktop != desktop) {
        if (m_desktop) {
            disconnect(m_desktop, nullptr, this, nullptr);
        }
        m_desktop = desktop;
        if (desktop) {
            connect(desktop, SIGNAL(screenChanged(int)), this, SLOT(updatePlace()));
        }
    }
    const bool first = desktop ? desktop->property("screen").toInt() == 0 : screen == QGuiApplication::primaryScreen();
    const QPoint at = screen ? screen->geometry().topLeft() : QPoint();
    ecam_set_place(m_source->engine(), m_scene, screen, first, at.x(), at.y());
    m_source->tell();
    updateActive();
}

void EcamDisplay::setRunning(bool running)
{
    if (m_running != running) {
        m_running = running;
        Q_EMIT runningChanged();
        updateActive();
    }
}

void EcamDisplay::updateActive()
{
    // Plasma keeps the wallpaper of a screen that was unplugged.
    const bool active = m_running && m_scene && window();
    if (m_active != active) {
        m_active = active;
        ecam_set_running(m_source->engine(), m_scene, active);
        m_source->addRunning(active ? 1 : -1);
        m_source->tell();
    }
}

void EcamDisplay::setWantsNotices(bool wants)
{
    if (m_wantsNotices != wants) {
        m_wantsNotices = wants;
        Q_EMIT wantsNoticesChanged();
        m_source->electCounter();
    }
}

void EcamDisplay::setCountsNotices(bool counts)
{
    if (m_countsNotices != counts) {
        m_countsNotices = counts;
        Q_EMIT countsNoticesChanged();
    }
}

static QStringList names(const EcamEngine *engine, const EcamSceneBuffer *scene, uint32_t kind)
{
    QByteArray text(4096, Qt::Uninitialized);
    text.truncate(qsizetype(ecam_names(engine, scene, kind, text.data(), size_t(text.size()))));
    return QString::fromUtf8(text).split(u'\n', Qt::SkipEmptyParts);
}

QStringList EcamDisplay::gpus() const
{
    return names(nullptr, nullptr, 0);
}

void EcamDisplay::updateNames()
{
    // Only the settings page asks for them.
    if (!m_preview) {
        return;
    }
    const QStringList disks = names(m_source->engine(), m_scene, 1);
    const QStringList fans = names(m_source->engine(), m_scene, 2);
    if (m_disks != disks || m_fans != fans) {
        m_disks = disks;
        m_fans = fans;
        Q_EMIT namesChanged();
    }
}

QVariantMap EcamDisplay::sharedSettings() const
{
    return m_source->sharedSettings();
}

void EcamDisplay::setNotices(int messages, int mail, int other, bool doNotDisturb)
{
    const auto count = [](int n) {
        return uint16_t(qBound(0, n, 0xffff));
    };
    ecam_set_notices(m_source->engine(), count(messages), count(mail), count(other), doNotDisturb);
}

void EcamDisplay::choosePage()
{
    if (m_scene) {
        ecam_choose_page(m_scene);
        build();
    }
}

QStringList EcamDisplay::categories(const QString &desktopEntry)
{
    const auto known = m_categories.constFind(desktopEntry);
    if (known != m_categories.constEnd()) {
        return *known;
    }
    QStringList found;
    QFile file(QStandardPaths::locate(QStandardPaths::ApplicationsLocation, desktopEntry + u".desktop"));
    if (!desktopEntry.isEmpty() && !file.fileName().isEmpty() && file.open(QIODevice::ReadOnly)) {
        while (!file.atEnd()) {
            const QByteArray line = file.readLine().trimmed();
            if (line.startsWith("Categories=")) {
                found = QString::fromUtf8(line.mid(11)).split(u';', Qt::SkipEmptyParts);
                break;
            }
        }
    }
    m_categories.insert(desktopEntry, found);
    return found;
}

void EcamDisplay::itemChange(ItemChange change, const ItemChangeData &data)
{
    QQuickItem::itemChange(change, data);
    if (change == ItemDevicePixelRatioHasChanged) {
        build();
    } else if (change == ItemSceneChange) {
        // `this` as the receiver, so only connections made here are cut.
        if (m_window) {
            disconnect(m_window, nullptr, this, nullptr);
        }
        m_window = data.window;
        if (data.window) {
            connect(data.window, &QWindow::screenChanged, this, &EcamDisplay::updatePlace);
        }
        updatePlace();
    }
}

void EcamDisplay::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    if (now.size() != before.size()) {
        build();
    }
}

void EcamDisplay::refresh()
{
    if (!m_scene) {
        return;
    }
    const EcamRole role = ecam_role(m_source->engine(), m_scene);
    if (role.displays != m_role.displays || role.page != m_role.page || role.given != m_role.given) {
        m_role = role;
        Q_EMIT roleChanged();
    }
    // What nobody sees can wait, but not the very first picture.
    if (m_active || !m_drawn) {
        build();
    }
}

void EcamDisplay::build()
{
    if (!m_scene || !window() || width() <= 0 || height() <= 0) {
        return;
    }
    // The preview is shown smaller than it is.
    const qreal shown = mapRectToScene(QRectF(0, 0, width(), height())).width() / width();
    const qreal scale = window()->effectiveDevicePixelRatio() * (shown > 0 ? shown : 1);
    const uint32_t stale = ecam_build(m_source->engine(), m_scene, float(width()), float(height()), float(scale));
    m_stale |= stale | (scale != m_scale ? s_text : 0);
    m_scale = scale;
    m_drawn = true;
    if (m_stale) {
        update();
    }
}

// Runs on the render thread while the GUI thread is blocked.
QSGNode *EcamDisplay::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    auto *root = static_cast<RootNode *>(old);
    if (!m_drawn || width() <= 0 || height() <= 0) {
        delete root;
        return nullptr;
    }
    if (!root) {
        root = new RootNode;
        m_stale = s_shapes | s_text;
    }
    const EcamSceneData scene = ecam_scene_data(m_scene);
    if (m_stale & s_shapes) {
        QSGGeometry *geometry = root->shapes->geometry();
        if (geometry->vertexCount() != int(scene.vertexCount) || geometry->indexCount() != int(scene.indexCount)) {
            geometry->allocate(int(scene.vertexCount), int(scene.indexCount));
        }
        std::memcpy(geometry->vertexData(), scene.vertices, scene.vertexCount * sizeof(EcamVertex));
        std::memcpy(geometry->indexData(), scene.indices, scene.indexCount * sizeof(uint16_t));
        root->shapes->markDirty(QSGNode::DirtyGeometry);
    }
    if (m_stale & s_text) {
        root->text->show(scene, m_scale, window());
    }
    m_stale = 0;
    return root;
}

#include "moc_ecamdisplay.cpp"
