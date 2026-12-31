//! Alembic (Ogawa VFX Animation Cache) 3D mesh interchange.

use crate::mesh::TriangleMesh;
use encodercraft_core::EncoderError;

const ALEMBIC_OGAWA_MAGIC: &[u8; 5] = b"Ogawa";
const HDF5_MAGIC: &[u8; 8] = b"\x89HDF\r\n\x1a\n";

/// Converts a `craft_mesh::Scene` into a merged `TriangleMesh`.
pub(crate) fn scene_to_triangle_mesh(name: &str, scene: &craft_mesh::Scene) -> Result<TriangleMesh, EncoderError> {
    let mut out = TriangleMesh::new(name);
    for src in &scene.meshes {
        let base_vertex = u32::try_from(out.vertices.len()).map_err(|_| EncoderError::InvalidContainer("mesh vertex count exceeds u32".into()))?;
        for pos in &src.positions {
            out.vertices.push([pos[0] as f32, pos[1] as f32, pos[2] as f32]);
        }
        let vertex_count = src.positions.len();
        for part in &src.parts {
            for face in part.faces() {
                if face.len() < 3 {
                    continue;
                }
                let p0 = face[0].position as usize;
                if p0 >= vertex_count {
                    return Err(EncoderError::InvalidContainer(format!("mesh face vertex index {p0} out of bounds")));
                }
                let v0 = base_vertex.checked_add(face[0].position).ok_or_else(|| EncoderError::InvalidContainer("mesh index overflow".into()))?;
                for i in 1..(face.len() - 1) {
                    let p1 = face[i].position as usize;
                    let p2 = face[i + 1].position as usize;
                    if p1 >= vertex_count || p2 >= vertex_count {
                        return Err(EncoderError::InvalidContainer("mesh face vertex index out of bounds".into()));
                    }
                    let v1 = base_vertex.checked_add(face[i].position).ok_or_else(|| EncoderError::InvalidContainer("mesh index overflow".into()))?;
                    let v2 =
                        base_vertex.checked_add(face[i + 1].position).ok_or_else(|| EncoderError::InvalidContainer("mesh index overflow".into()))?;
                    out.indices.push([v0, v1, v2]);
                }
            }
        }
    }

    if out.vertices.is_empty() || out.indices.is_empty() {
        return Err(EncoderError::InvalidContainer(format!("{name} archive contains no triangle mesh geometry")));
    }

    out.generate_flat_normals();
    Ok(out)
}

/// Parses an Alembic (.abc Ogawa) archive into a `TriangleMesh` using `craft-mesh`.
/// HDF5-based Alembic files are refused with `EncoderError::UnsupportedCodec`.
pub fn parse_alembic(bytes: &[u8]) -> Result<TriangleMesh, EncoderError> {
    if bytes.starts_with(HDF5_MAGIC) {
        return Err(EncoderError::UnsupportedCodec(
            "HDF5-based Alembic (.abc) is not supported; re-export as Alembic Ogawa (default since Alembic 1.5)".into(),
        ));
    }
    if !bytes.starts_with(ALEMBIC_OGAWA_MAGIC) {
        return Err(EncoderError::InvalidContainer("not an Alembic archive: unrecognized magic header".into()));
    }

    let scene = craft_mesh::abc::read(bytes, &craft_mesh::Limits::default()).map_err(|err| match err {
        craft_mesh::Error::Unsupported(msg) => EncoderError::UnsupportedCodec(format!("unsupported Alembic archive: {msg}")),
        other => EncoderError::InvalidContainer(format!("failed to parse Alembic Ogawa archive: {other}")),
    })?;

    scene_to_triangle_mesh("AlembicMesh", &scene)
}

/// Alembic (.abc) Ogawa export is not yet supported.
/// Returns `EncoderError::UnsupportedCodec` rather than emitting a non-conformant file.
pub fn write_alembic_ogawa(_mesh: &TriangleMesh) -> Result<Vec<u8>, EncoderError> {
    Err(EncoderError::UnsupportedCodec(
        "Alembic (.abc) Ogawa export is not yet implemented; export to GLB, USDZ, USDC, OBJ, STL, or PLY instead".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alembic_rejects_corrupt_hdf5_and_stub_write() {
        let mut mesh = TriangleMesh::new("AbcBox");
        mesh.vertices = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        mesh.indices = vec![[0, 1, 2]];

        assert!(matches!(write_alembic_ogawa(&mesh), Err(EncoderError::UnsupportedCodec(_))));
        assert!(matches!(parse_alembic(HDF5_MAGIC), Err(EncoderError::UnsupportedCodec(_))));
        assert!(matches!(parse_alembic(b"Ogawa\x01garbage"), Err(EncoderError::InvalidContainer(_))));
        assert!(matches!(parse_alembic(b"NOT_ABC"), Err(EncoderError::InvalidContainer(_))));
    }
}
