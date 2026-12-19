#pragma once

#include "ecam.h"

#include <QHash>
#include <QImage>
#include <QRawFont>
#include <QSGGeometryNode>
#include <QSGTexture>
#include <QSGTextureMaterial>

#include <memory>
#include <utility>

class QQuickWindow;

// All text of a display as one mesh. With a QSGTextNode for each piece, Qt sorts
// and batches every one of them again whenever a single digit changes.
//
// Each letter is kept as an image in its size, colour and place between two
// pixels, so it lands on whole pixels and needs no shader of its own.
class EcamText : public QSGGeometryNode
{
public:
    EcamText();

    /// `scale` is the number of physical pixels per unit of the scene.
    void show(const EcamSceneData &scene, qreal scale, QQuickWindow *window);

private:
    struct Glyph {
        /// Where it is in the image, and where that goes from the pen position.
        QRect place;
        QPoint offset;
    };
    using Key = std::pair<quint64, quint64>;

    /// Returns whether all letters had room in the image.
    bool fill(const EcamSceneData &scene, qreal scale);
    const Glyph *glyph(char32_t letter, int size, int part, const uint8_t (&rgba)[4]);
    QPainterPath outline(char32_t letter, int size);
    void forget();

    QSGGeometry m_geometry;
    QSGTextureMaterial m_material;
    std::unique_ptr<QSGTexture> m_texture;
    QImage m_image;
    /// Where the next letter goes, and the height of its row.
    QPoint m_next;
    int m_row = 0;
    bool m_changed = false;
    QHash<Key, Glyph> m_glyphs;
    QHash<int, QRawFont> m_fonts;
};
