#include "ecamdisplay.h"

#include <QFile>
#include <QFontDatabase>
#include <QQuickWindow>
#include <QSGGeometryNode>
#include <QSGTextNode>
#include <QSGVertexColorMaterial>
#include <QStandardPaths>
#include <QTextLayout>

#include <cstring>
#include <vector>

static_assert(sizeof(EcamVertex) == sizeof(QSGGeometry::ColoredPoint2D));

static QString fontFamily()
{
    static const QString family = [] {
        const int id = QFontDatabase::addApplicationFont(QStringLiteral(":/ecam/B612Mono-Regular.ttf"));
        const QStringList families = QFontDatabase::applicationFontFamilies(id);
        return families.isEmpty() ? QStringLiteral("monospace") : families.constFirst();
    }();
    return family;
}

namespace
{
// One piece of text and what it currently shows.
struct Label {
    QSGTextNode *node;
    EcamTextRun run;
    QByteArray text;

    bool shows(const EcamTextRun &r, QByteArrayView t) const
    {
        return run.x == r.x && run.y == r.y && run.size == r.size && std::memcmp(run.rgba, r.rgba, 4) == 0 && text == t;
    }
};

struct RootNode : QSGNode {
    QSGGeometryNode *shapes = nullptr;
    std::vector<Label> labels;
};
}

EcamDisplay::EcamDisplay(QQuickItem *parent)
    : QQuickItem(parent)
    , m_source(EcamSource::instance())
    , m_scene(ecam_scene_new())
{
    setFlag(ItemHasContents);
    connect(m_source.get(), &EcamSource::changed, this, &QQuickItem::update, Qt::QueuedConnection);
    connect(m_source.get(), &EcamSource::changed, this, &EcamDisplay::updateNames, Qt::QueuedConnection);
}

EcamDisplay::~EcamDisplay()
{
    setRunning(false);
    ecam_scene_free(m_scene);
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

void EcamDisplay::componentComplete()
{
    QQuickItem::componentComplete();
    updateNames();
    apply();
}

void EcamDisplay::apply()
{
    if (!isComponentComplete()) {
        return;
    }
    QByteArray text;
    for (auto it = m_settings.cbegin(); it != m_settings.cend(); ++it) {
        text += it.key().toUtf8() + '=' + it.value().toString().replace(u'\n', u' ').toUtf8() + '\n';
    }
    if (text != m_applied) {
        m_applied = text;
        ecam_configure(m_preview ? nullptr : m_source->engine(), m_scene, text.constData());
        update();
    }
}

static QStringList names(const EcamEngine *engine, uint32_t kind)
{
    QByteArray text(4096, Qt::Uninitialized);
    text.truncate(qsizetype(ecam_names(engine, kind, text.data(), size_t(text.size()))));
    return QString::fromUtf8(text).split(u'\n', Qt::SkipEmptyParts);
}

QStringList EcamDisplay::gpus() const
{
    return names(nullptr, 0);
}

void EcamDisplay::updateNames()
{
    // Only the settings page asks for them.
    if (!m_preview) {
        return;
    }
    const QStringList disks = names(m_source->engine(), 1);
    const QStringList fans = names(m_source->engine(), 2);
    if (m_disks != disks || m_fans != fans) {
        m_disks = disks;
        m_fans = fans;
        Q_EMIT namesChanged();
    }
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
    ecam_choose_page(m_scene);
    update();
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

void EcamDisplay::setRunning(bool running)
{
    if (m_running != running) {
        m_running = running;
        m_source->addRunning(running ? 1 : -1);
        Q_EMIT runningChanged();
    }
}

void EcamDisplay::itemChange(ItemChange change, const ItemChangeData &data)
{
    if (change == ItemDevicePixelRatioHasChanged) {
        update();
    }
    QQuickItem::itemChange(change, data);
}

void EcamDisplay::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    if (now.size() != before.size()) {
        update();
    }
}

// Runs on the render thread while the GUI thread is blocked.
QSGNode *EcamDisplay::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    auto *root = static_cast<RootNode *>(old);
    if (!m_source->engine() || width() <= 0 || height() <= 0) {
        delete root;
        return nullptr;
    }
    if (!root) {
        root = new RootNode;
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 0, 0, QSGGeometry::UnsignedShortType);
        geometry->setDrawingMode(QSGGeometry::DrawTriangles);
        root->shapes = new QSGGeometryNode;
        root->shapes->setGeometry(geometry);
        root->shapes->setMaterial(new QSGVertexColorMaterial);
        root->shapes->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
        root->appendChildNode(root->shapes);
    }

    const EcamSceneData scene = ecam_build(m_source->engine(), m_scene, width(), height(), window()->effectiveDevicePixelRatio());

    QSGGeometry *geometry = root->shapes->geometry();
    geometry->allocate(int(scene.vertexCount), int(scene.indexCount));
    std::memcpy(geometry->vertexData(), scene.vertices, scene.vertexCount * sizeof(EcamVertex));
    std::memcpy(geometry->indexData(), scene.indices, scene.indexCount * sizeof(uint16_t));
    root->shapes->markDirty(QSGNode::DirtyGeometry);

    // Text layout is the expensive part, and most labels never change.
    while (root->labels.size() > scene.runCount) {
        root->removeChildNode(root->labels.back().node);
        delete root->labels.back().node;
        root->labels.pop_back();
    }
    QFont font(fontFamily());
    for (size_t i = 0; i < scene.runCount; ++i) {
        const EcamTextRun &run = scene.runs[i];
        const QByteArrayView text(scene.text + run.offset, qsizetype(run.len));
        if (i == root->labels.size()) {
            QSGTextNode *node = window()->createTextNode();
            node->setFlag(QSGNode::OwnedByParent);
            root->appendChildNode(node);
            root->labels.push_back({node, {}, {}});
        }
        Label &label = root->labels[i];
        if (label.shows(run, text)) {
            continue;
        }
        label.run = run;
        label.text = text.toByteArray();
        label.node->clear();
        font.setPixelSize(qMax(1, qRound(run.size)));
        QTextLayout layout(QString::fromUtf8(text), font);
        layout.beginLayout();
        QTextLine line = layout.createLine();
        line.setLineWidth(width());
        layout.endLayout();
        label.node->setColor(QColor(run.rgba[0], run.rgba[1], run.rgba[2], run.rgba[3]));
        label.node->addTextLayout(QPointF(run.x, run.y - line.ascent()), &layout);
    }
    return root;
}

#include "moc_ecamdisplay.cpp"
