#include "ecamtext.h"

#include <QFile>
#include <QFont>
#include <QGlyphRun>
#include <QPainter>
#include <QPainterPath>
#include <QQuickWindow>
#include <QTextLayout>

#include <cmath>

/// Width of every letter in ems; ADVANCE in crates/ecam-core/src/scene.rs.
static constexpr qreal s_advance = 0.65;
/// Sizes are told apart in steps of this part of a pixel, places in quarters.
static constexpr int s_sizes = 16;
static constexpr int s_parts = 4;
static constexpr int s_width = 512;
static constexpr int s_mostHeight = 2048;

EcamText::EcamText()
    : m_geometry(QSGGeometry::defaultAttributes_TexturedPoint2D(), 0, 0, QSGGeometry::UnsignedShortType)
{
    m_geometry.setDrawingMode(QSGGeometry::DrawTriangles);
    setGeometry(&m_geometry);
    m_material.setFiltering(QSGTexture::Linear);
    setMaterial(&m_material);
}

void EcamText::forget()
{
    m_glyphs.clear();
    m_fonts.clear();
    m_image = QImage();
    m_next = QPoint();
    m_row = 0;
}

void EcamText::show(const EcamSceneData &scene, qreal scale, QQuickWindow *window)
{
    // Full of sizes and colours that are no longer used: start again.
    if (!fill(scene, scale)) {
        forget();
        fill(scene, scale);
    }
    if (m_changed && !m_image.isNull()) {
        m_changed = false;
        std::unique_ptr<QSGTexture> texture(window->createTextureFromImage(m_image, QQuickWindow::TextureHasAlphaChannel));
        m_material.setTexture(texture.get());
        m_texture = std::move(texture);
        markDirty(QSGNode::DirtyMaterial);
    }
    markDirty(QSGNode::DirtyGeometry);
}

bool EcamText::fill(const EcamSceneData &scene, qreal scale)
{
    struct Quad {
        QRect place;
        QPoint at;
    };
    QList<Quad> quads;
    quads.reserve(qsizetype(scene.textLen));
    for (size_t i = 0; i < scene.runCount; ++i) {
        const EcamTextRun &run = scene.runs[i];
        const QList<uint> letters = QString::fromUtf8(scene.text + run.offset, qsizetype(run.len)).toUcs4();
        const int size = qMax(s_sizes, qRound(run.size * scale * s_sizes));
        const int y = qRound(run.y * scale);
        for (qsizetype k = 0; k < letters.size(); ++k) {
            const qreal x = (run.x + qreal(k) * s_advance * run.size) * scale;
            const int steps = int(std::floor(x * s_parts + 0.5));
            const int part = ((steps % s_parts) + s_parts) % s_parts;
            if (letters[k] == U' ') {
                continue;
            }
            // Numbers change all the time. With all digits there from the start,
            // the image soon is complete and need not be uploaded again.
            if (letters[k] >= U'0' && letters[k] <= U'9') {
                for (char32_t digit = U'0'; digit <= U'9'; ++digit) {
                    if (!glyph(digit, size, part, run.rgba)) {
                        return false;
                    }
                }
            }
            const Glyph *g = glyph(letters[k], size, part, run.rgba);
            if (!g) {
                return false;
            }
            quads.append({g->place, QPoint((steps - part) / s_parts, y) + g->offset});
        }
    }

    // As many as 16-bit indices can count; a screen has about a thousand.
    const int n = int(qMin<qsizetype>(quads.size(), 0x10000 / 4));
    if (m_geometry.vertexCount() != 4 * n) {
        m_geometry.allocate(4 * n, 6 * n);
        quint16 *index = m_geometry.indexDataAsUShort();
        for (int i = 0; i < n; ++i) {
            for (const int corner : {0, 1, 2, 2, 1, 3}) {
                *index++ = quint16(4 * i + corner);
            }
        }
    }
    auto *vertex = m_geometry.vertexDataAsTexturedPoint2D();
    const QSizeF all = m_image.size();
    for (int i = 0; i < n; ++i) {
        const auto &[place, at] = quads[i];
        for (const QPoint corner : {QPoint(0, 0), QPoint(1, 0), QPoint(0, 1), QPoint(1, 1)}) {
            const QPoint d(corner.x() * place.width(), corner.y() * place.height());
            vertex++->set(float((at.x() + d.x()) / scale), float((at.y() + d.y()) / scale), //
                          float((place.x() + d.x()) / all.width()), float((place.y() + d.y()) / all.height()));
        }
    }
    return true;
}

const EcamText::Glyph *EcamText::glyph(char32_t letter, int size, int part, const uint8_t (&rgba)[4])
{
    const quint32 color = qRgba(rgba[0], rgba[1], rgba[2], rgba[3]);
    const Key key(quint64(letter) << 32 | color, quint64(size) << 8 | quint64(part));
    if (const auto known = m_glyphs.constFind(key); known != m_glyphs.constEnd()) {
        return &*known;
    }
    const QPainterPath path = outline(letter, size).translated(qreal(part) / s_parts, 0);
    // One clear pixel around it, so that neighbours never shine through.
    const QRect bounds = path.boundingRect().toAlignedRect().adjusted(-1, -1, 1, 1);
    if (m_next.x() + bounds.width() > s_width) {
        m_next = QPoint(0, m_next.y() + m_row);
        m_row = 0;
    }
    m_row = qMax(m_row, bounds.height());
    const int bottom = m_next.y() + m_row;
    if (bottom > s_mostHeight || bounds.width() > s_width) {
        return nullptr;
    }
    if (bottom > m_image.height()) {
        const int height = qMin(s_mostHeight, (bottom + 127) / 128 * 128);
        if (m_image.isNull()) {
            m_image = QImage(s_width, height, QImage::Format_RGBA8888_Premultiplied);
            m_image.fill(Qt::transparent);
        } else {
            m_image = m_image.copy(0, 0, s_width, height);
        }
    }
    QPainter painter(&m_image);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.translate(m_next - bounds.topLeft());
    painter.fillPath(path, QColor::fromRgba(color));
    m_changed = true;
    const Glyph made{QRect(m_next, bounds.size()), bounds.topLeft()};
    m_next.rx() += bounds.width();
    return &*m_glyphs.insert(key, made);
}

QPainterPath EcamText::outline(char32_t letter, int size)
{
    static const QByteArray data = [] {
        QFile file(QStringLiteral(":/ecam/B612Mono-Regular.ttf"));
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }();
    const qreal pixels = qreal(size) / s_sizes;
    auto font = m_fonts.find(size);
    if (font == m_fonts.end()) {
        font = m_fonts.insert(size, QRawFont(data, pixels, QFont::PreferNoHinting));
    }
    const QString text = QString::fromUcs4(&letter, 1);
    const QList<quint32> found = font->glyphIndexesForString(text);
    if (!found.isEmpty() && found.constFirst() != 0) {
        return font->pathForGlyph(found.constFirst());
    }
    // A letter that the font lacks, as the name of a disk may have.
    QTextLayout layout(text, QFont(QStringLiteral("monospace")));
    layout.beginLayout();
    layout.createLine();
    layout.endLayout();
    const QList<QGlyphRun> runs = layout.glyphRuns();
    if (runs.isEmpty() || runs.constFirst().glyphIndexes().isEmpty()) {
        return {};
    }
    QRawFont other = runs.constFirst().rawFont();
    other.setPixelSize(pixels);
    return other.pathForGlyph(runs.constFirst().glyphIndexes().constFirst());
}
