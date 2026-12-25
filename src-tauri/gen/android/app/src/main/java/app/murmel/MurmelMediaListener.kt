package app.murmel

import android.service.notification.NotificationListenerService

/**
 * Leerer Benachrichtigungs-Zuhörer. Murmel liest keine Benachrichtigungen. Android erlaubt einer
 * App den Zugriff auf die Wiedergabesteuerung anderer Player (Wiedergabeliste, „zum ersten Lied“)
 * aber nur, wenn sie diesen Dienst eingeschaltet hat („Benachrichtigungszugriff“).
 */
class MurmelMediaListener : NotificationListenerService()
