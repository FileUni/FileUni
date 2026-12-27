use crate::handlers::notify;
use utoipa::OpenApi;
#[derive(OpenApi)]
#[openapi(
    paths(
        notify::list_notifications,
        notify::get_unread_count,
        notify::mark_as_read,
        notify::mark_all_as_read,
        notify::delete_notifications,
        notify::admin_send_notification,
    ),
    components(
        schemas(
            notify::NotificationDto,
            notify::NotificationSelectionRequest,
            notify::AdminSendRequest,
            notify::ListParams,
            yh_response::Resp,
        )
    ),
    tags(
        (name = "notification", description = "Internal notification system")
    )
)]
pub struct NotifyApiDoc;
