#pragma once

#include "ecamsource.h"

#include <QHash>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QVariantMap>

class QScreen;

// Draws the ECAM as one batch of coloured triangles plus text. There is one for
// each screen, and one for the preview on the settings page.
class EcamDisplay : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    /// The names and values of contents/config/main.xml.
    Q_PROPERTY(QVariantMap settings READ settings WRITE setSettings NOTIFY settingsChanged)
    /// Only draw with the settings, without changing what is sampled.
    Q_PROPERTY(bool preview MEMBER m_preview NOTIFY previewChanged)
    /// The wallpaper whose screen a preview stands for.
    Q_PROPERTY(QQuickItem *standsFor READ standsFor WRITE setStandsFor NOTIFY standsForChanged)
    /// False stops all sampling and drawing.
    Q_PROPERTY(bool running MEMBER m_running WRITE setRunning NOTIFY runningChanged)
    /// What this screen shows, in terms of the settings Displays and Page.
    Q_PROPERTY(int displays READ displays NOTIFY roleChanged)
    Q_PROPERTY(int page READ page NOTIFY roleChanged)
    /// The page follows from the place of the screen, not from its setting.
    Q_PROPERTY(bool pageGiven READ pageGiven NOTIFY roleChanged)
    /// One display counts the notifications for all that want them.
    Q_PROPERTY(bool wantsNotices MEMBER m_wantsNotices WRITE setWantsNotices NOTIFY wantsNoticesChanged)
    Q_PROPERTY(bool countsNotices MEMBER m_countsNotices NOTIFY countsNoticesChanged)
    /// The units that Plasma is set to: 1 IEC, 2 JEDEC, 3 metric.
    Q_PROPERTY(int plasmaUnits READ plasmaUnits NOTIFY plasmaUnitsChanged)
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
    QQuickItem *standsFor() const
    {
        return m_standsFor;
    }
    void setStandsFor(QQuickItem *item);
    void setRunning(bool running);
    int displays() const
    {
        return m_role.displays;
    }
    int page() const
    {
        return m_role.page;
    }
    bool pageGiven() const
    {
        return m_role.given;
    }
    bool wantsNotices() const
    {
        return m_wantsNotices;
    }
    void setWantsNotices(bool wants);
    void setCountsNotices(bool counts);
    int plasmaUnits() const
    {
        return m_source->units();
    }
    QStringList gpus() const;

    Q_INVOKABLE void setNotices(int messages, int mail, int other, bool doNotDisturb);
    /// To be called when someone chooses a page, even the one that is set.
    Q_INVOKABLE void choosePage();
    /// The categories an application declares in its desktop file.
    Q_INVOKABLE QStringList categories(const QString &desktopEntry);
    /// What the screens have in common now; empty if there is nothing yet.
    Q_INVOKABLE QVariantMap sharedSettings() const;

Q_SIGNALS:
    void settingsChanged();
    void previewChanged();
    void standsForChanged();
    void runningChanged();
    void roleChanged();
    void wantsNoticesChanged();
    void countsNoticesChanged();
    void namesChanged();
    void plasmaUnitsChanged();
    /// Another screen has newer shared settings, which are to be stored here.
    void adopt(const QVariantMap &settings);

protected:
    void componentComplete() override;
    QSGNode *updatePaintNode(QSGNode *node, UpdatePaintNodeData *) override;
    void itemChange(ItemChange change, const ItemChangeData &data) override;
    void geometryChange(const QRectF &now, const QRectF &before) override;

private Q_SLOTS:
    void updatePlace();

private:
    void apply();
    void updateActive();
    void updateNames();
    /// Draws again if the picture has changed.
    void refresh();
    void build();

    std::shared_ptr<EcamSource> m_source;
    /// Exists once the component is complete.
    EcamSceneBuffer *m_scene = nullptr;
    QPointer<QQuickItem> m_standsFor;
    QPointer<QScreen> m_screen;
    QPointer<QQuickWindow> m_window;
    /// The desktop that the wallpaper belongs to, if Plasma tells.
    QPointer<QObject> m_desktop;
    QVariantMap m_settings;
    QByteArray m_applied;
    QStringList m_disks;
    QStringList m_fans;
    QHash<QString, QStringList> m_categories;
    EcamRole m_role{};
    /// Physical pixels per unit of this item.
    qreal m_scale = 1;
    /// What the scene graph does not show yet; see `ecam_build`.
    uint32_t m_stale = 0;
    /// A picture has been built.
    bool m_drawn = false;
    bool m_preview = false;
    bool m_running = false;
    /// Running, and on a screen.
    bool m_active = false;
    bool m_wantsNotices = false;
    bool m_countsNotices = false;
};
