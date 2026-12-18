using UnityEngine;

public partial class VisionPitch
{
    static Material sunsetInk;

    void PosterSky(Transform turf){
        if(!sunsetInk){
            var shader=Resources.Load<Shader>("PosterSky");
            if(!shader || !shader.isSupported)return;
            sunsetInk=new Material(shader){name="Sunset ink",hideFlags=HideFlags.HideAndDontSave};
        }
        // The shader projects this quad onto the far plane for every replay view.
        var sky=GameObject.CreatePrimitive(PrimitiveType.Quad);
        sky.name="Printed sunset";
        sky.transform.SetParent(turf,false);
        if(sky.TryGetComponent<Collider>(out var collider))collider.enabled=false;
        var renderer=sky.GetComponent<MeshRenderer>();
        renderer.sharedMaterial=sunsetInk;
        renderer.localBounds=new Bounds(Vector3.zero,Vector3.one*300);
        renderer.allowOcclusionWhenDynamic=false;
        renderer.shadowCastingMode=UnityEngine.Rendering.ShadowCastingMode.Off;
        renderer.receiveShadows=false;
    }
}
