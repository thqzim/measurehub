use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::health,
        crate::database_health,
        crate::list_equipment_types,
        crate::list_manufacturers,
        crate::list_measurement_attributes,
        crate::list_equipment,
        crate::get_equipment
    ),
    components(
        schemas(
            crate::EquipmentTypeResponse,
            crate::ManufacturerResponse,
            crate::MeasurementAttributeResponse,
            crate::EquipmentSummary,
            crate::EquipmentListResponse,
            crate::ManufacturerSummary,
            crate::EquipmentTypeSummary,
            crate::EquipmentMeasurementResponse,
            crate::EquipmentDetailResponse
        )
    ),
    tags(
        (name = "System", description = "Application and database health checks"),
        (name = "Reference Data", description = "Equipment categories, manufacturers and measurement attributes"),
        (name = "Equipment Catalogue", description = "Browse, search and retrieve equipment records")
    ),
    info(
        title = "MeasureHub API",
        version = "1.0.0",
        description = "REST API for industrial equipment specifications, measurements, submissions and review workflows."
    )
)]
pub struct ApiDoc;
