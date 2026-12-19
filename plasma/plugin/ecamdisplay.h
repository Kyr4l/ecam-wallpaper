#pragma once

#include "ecamsource.h"

#include <QHash>
#include <QQuickItem>
#include <QVariantMap>

// Draws the ECAM as one batch of coloured triangles plus text.
class EcamDisplay : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    /// The names and values of contents/config/main.xml.
    Q_PROPERTY(QVariantMap settings READ settings WRITE setSettings NOTIFY settingsChanged)
    /// Only draw with the settings, without changing what is sampled.
    Q_PROPERTY(bool preview MEMBER m_preview NOTIFY previewChanged)
    /// False stops all sampling and drawing.
    Q_PROPERTY(bool running MEMBER m_running WRITE setRunning NOTIFY runningChanged)
    /// What the hardware is called, for the settings page.
    Q_PROPERTY(QStringList gpus READ gpus CONSTANT)
    Q_PROPERTY(QStringList disks MEMBER m_disks NOTIFY namesChanged)
    Q_PROPERTY(QStringList fans MEMBER m_fans NOTIFY namesChanged)

public:
    explicit EcamDisplay(QQuickItem *parent = nullptr);
    ~EcamDisplay() override;

    QVariantMap settings() const
    {
        return m_settings;
    }
    void setSettings(const QVariantMap &settings);
    void setRunning(bool running);
    QStringList gpus() const;

    Q_INVOKABLE void setNotices(int messages, int mail, int other, bool doNotDisturb);
    /// To be called when someone chooses a page, even the one that is set.
    Q_INVOKABLE void choosePage();
    /// The categories an application declares in its desktop file.
    Q_INVOKABLE QStringList categories(const QString &desktopEntry);

Q_SIGNALS:
    void settingsChanged();
    void previewChanged();
    void runningChanged();
    void namesChanged();

protected:
    void componentComplete() override;
    QSGNode *updatePaintNode(QSGNode *node, UpdatePaintNodeData *) override;
    void itemChange(ItemChange change, const ItemChangeData &data) override;
    void geometryChange(const QRectF &now, const QRectF &before) override;

private:
    void apply();
    void updateNames();

    std::shared_ptr<EcamSource> m_source;
    EcamSceneBuffer *m_scene;
    QVariantMap m_settings;
    QByteArray m_applied;
    QStringList m_disks;
    QStringList m_fans;
    QHash<QString, QStringList> m_categories;
    bool m_preview = false;
    bool m_running = false;
};
