//! Universal Scene Description Crate (Binary USDC) 3D mesh interchange.

use crate::mesh::TriangleMesh;
use craft_usd::scene::{PrimSpec, UsdAttr, UsdLayer, UsdPrim, UsdValue, Val};
use encodercraft_core::EncoderError;

const USDC_MAGIC: &[u8; 8] = b"PXR-USDC";

/// Parses a binary USDC file into a `TriangleMesh` using `craft-usd`.
pub fn parse_usdc(bytes: &[u8]) -> Result<TriangleMesh, EncoderError> {
    if !bytes.starts_with(USDC_MAGIC) {
        return Err(EncoderError::InvalidContainer("not a binary USDC crate file: missing PXR-USDC magic".into()));
    }

    let layer = craft_usd::scene::read_layer(bytes).map_err(|e| EncoderError::InvalidContainer(format!("failed to parse binary USDC crate: {e}")))?;

    let mut mesh = TriangleMesh::new("UsdcMesh");
    for prim in &layer.prims {
        append_usd_prim(&mut mesh, prim)?;
    }

    if mesh.vertices.is_empty() || mesh.indices.is_empty() {
        return Err(EncoderError::InvalidContainer("binary USDC crate contains no triangle mesh geometry".into()));
    }

    mesh.generate_flat_normals();
    Ok(mesh)
}

fn append_usd_prim(out: &mut TriangleMesh, prim: &PrimSpec) -> Result<(), EncoderError> {
    if let (Some(Val::Num(points)), Some(Val::Num(indices))) =
        (prim.props.get("points").and_then(|p| p.value.as_ref()), prim.props.get("faceVertexIndices").and_then(|p| p.value.as_ref()))
    {
        if points.len() % 3 != 0 {
            return Err(EncoderError::InvalidContainer("USDC mesh `points` length is not a multiple of 3".into()));
        }
        let base_vertex =
            u32::try_from(out.vertices.len()).map_err(|_| EncoderError::InvalidContainer("USDC mesh vertex count exceeds u32".into()))?;
        for chunk in points.as_chunks::<3>().0 {
            out.vertices.push([chunk[0] as f32, chunk[1] as f32, chunk[2] as f32]);
        }

        let point_count = points.len() / 3;
        let index_of = |raw: f64| -> Result<u32, EncoderError> {
            if !raw.is_finite() || raw < 0.0 || raw.fract() != 0.0 {
                return Err(EncoderError::InvalidContainer(format!("invalid USDC face vertex index: {raw}")));
            }
            let local = raw as usize;
            if local >= point_count {
                return Err(EncoderError::InvalidContainer(format!("USDC face vertex index {local} out of bounds ({point_count} points)")));
            }
            let local_u32 = u32::try_from(local).map_err(|_| EncoderError::InvalidContainer("USDC index exceeds u32".into()))?;
            base_vertex.checked_add(local_u32).ok_or_else(|| EncoderError::InvalidContainer("USDC merged vertex index overflow".into()))
        };

        if let Some(Val::Num(counts)) = prim.props.get("faceVertexCounts").and_then(|p| p.value.as_ref()) {
            let mut cursor = 0usize;
            for &raw_count in counts {
                if !raw_count.is_finite() || raw_count < 3.0 || raw_count.fract() != 0.0 {
                    return Err(EncoderError::InvalidContainer(format!("invalid USDC faceVertexCounts entry: {raw_count}")));
                }
                let n = raw_count as usize;
                let end = cursor.checked_add(n).ok_or_else(|| EncoderError::InvalidContainer("USDC faceVertexCounts overflow".into()))?;
                let face = indices
                    .get(cursor..end)
                    .ok_or_else(|| EncoderError::InvalidContainer("USDC faceVertexIndices shorter than faceVertexCounts".into()))?;
                let v0 = index_of(face[0])?;
                for i in 1..(n - 1) {
                    let v1 = index_of(face[i])?;
                    let v2 = index_of(face[i + 1])?;
                    out.indices.push([v0, v1, v2]);
                }
                cursor = end;
            }
        } else {
            for tri in indices.as_chunks::<3>().0 {
                out.indices.push([index_of(tri[0])?, index_of(tri[1])?, index_of(tri[2])?]);
            }
        }
    }

    Ok(())
}

/// Sanitizes a mesh name into a valid USD prim identifier.
fn sanitize_prim_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().max(4));
    for (idx, ch) in raw.chars().enumerate() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_';
        if idx == 0 && ch.is_ascii_digit() {
            out.push('_');
        }
        out.push(if valid { ch } else { '_' });
    }
    if out.is_empty() { "Mesh".to_string() } else { out }
}

/// Serializes a `TriangleMesh` to a conformant binary USDC Crate (0.8.0) file via `craft-usd`.
pub fn write_usdc(mesh: &TriangleMesh) -> Result<Vec<u8>, EncoderError> {
    if mesh.vertices.is_empty() || mesh.indices.is_empty() {
        return Err(EncoderError::InvalidJobSpec("cannot write empty mesh to binary USDC".into()));
    }

    let mut flat_indices = Vec::with_capacity(mesh.indices.len().saturating_mul(3));
    let mut face_counts = Vec::with_capacity(mesh.indices.len());
    for tri in &mesh.indices {
        let i0 = i32::try_from(tri[0]).map_err(|_| EncoderError::InvalidJobSpec("USDC vertex index exceeds i32::MAX".into()))?;
        let i1 = i32::try_from(tri[1]).map_err(|_| EncoderError::InvalidJobSpec("USDC vertex index exceeds i32::MAX".into()))?;
        let i2 = i32::try_from(tri[2]).map_err(|_| EncoderError::InvalidJobSpec("USDC vertex index exceeds i32::MAX".into()))?;
        if (i0 as usize) >= mesh.vertices.len() || (i1 as usize) >= mesh.vertices.len() || (i2 as usize) >= mesh.vertices.len() {
            return Err(EncoderError::InvalidJobSpec("USDC triangle index out of bounds".into()));
        }
        flat_indices.push(i0);
        flat_indices.push(i1);
        flat_indices.push(i2);
        face_counts.push(3i32);
    }

    let mut prim = UsdPrim::new(&sanitize_prim_name(&mesh.name), "Mesh");
    prim.attrs.push(UsdAttr::new("points", "point3f[]", Some(UsdValue::Vec3fs(mesh.vertices.clone()))));
    prim.attrs.push(UsdAttr::new("faceVertexCounts", "int[]", Some(UsdValue::Ints(face_counts))));
    prim.attrs.push(UsdAttr::new("faceVertexIndices", "int[]", Some(UsdValue::Ints(flat_indices))));

    if !mesh.normals.is_empty() && mesh.normals.len() == mesh.vertices.len() {
        let mut normals = UsdAttr::new("normals", "normal3f[]", Some(UsdValue::Vec3fs(mesh.normals.clone())));
        normals.interpolation = Some("vertex".to_string());
        prim.attrs.push(normals);
    }

    let layer = UsdLayer::new(prim);
    craft_usd::scene::write_usdc(&layer).map_err(|e| EncoderError::Internal(format!("failed to encode binary USDC crate: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usdc_roundtrip_preserves_geometry() {
        let mut mesh = TriangleMesh::new("UsdcBox");
        mesh.vertices = vec![[0.0, 0.0, 0.0], [2.5, 0.0, 0.0], [0.0, 3.0, 1.5], [2.5, 3.0, 1.5]];
        mesh.indices = vec![[0, 1, 2], [1, 3, 2]];
        mesh.generate_flat_normals();

        let usdc_bytes = write_usdc(&mesh).expect("write_usdc should produce valid crate");
        assert!(usdc_bytes.starts_with(USDC_MAGIC));

        let parsed = parse_usdc(&usdc_bytes).expect("parse_usdc should decode written crate");
        assert_eq!(parsed.vertices.len(), 4);
        assert_eq!(parsed.indices.len(), 2);
        assert!((parsed.vertices[1][0] - 2.5).abs() < 1e-5);
        assert!((parsed.vertices[3][1] - 3.0).abs() < 1e-5);
        assert!((parsed.vertices[3][2] - 1.5).abs() < 1e-5);
    }

    #[test]
    fn test_usdc_rejects_corrupt_and_fake_headers() {
        assert!(parse_usdc(b"NOT-USDC").is_err());
        assert!(parse_usdc(b"PXR-USDC\x00\x08\x00\x00\x00\x00\x00\x00def Xform \"fake\" {}").is_err());
    }
}
