Shader "GOAT/PosterSky" {
SubShader {
    Tags { "Queue"="Geometry+499" "RenderType"="Opaque" "DisableBatching"="True" }
    Pass {
        Cull Off ZWrite Off ZTest LEqual
        CGPROGRAM
        #pragma vertex vert
        #pragma fragment frag
        #pragma target 3.0
        #include "UnityCG.cginc"

        struct Out { float4 pos:SV_POSITION; float3 ray:TEXCOORD0; };
        Out vert(appdata_base v){
            Out o;
            float2 xy=v.vertex.xy*2;
            #if defined(UNITY_REVERSED_Z)
                o.pos=float4(xy,0,1);
            #else
                o.pos=float4(xy,1,1);
            #endif
            // Orthographic replays see a distant backdrop with a fixed angular span.
            float2 span=1/float2(UNITY_MATRIX_P._m00,UNITY_MATRIX_P._m11);
            span=lerp(span,.32*float2(unity_OrthoParams.x/max(.01,unity_OrthoParams.y),_ProjectionParams.x),unity_OrthoParams.w);
            o.ray=mul((float3x3)unity_CameraToWorld,float3(xy*span,1));
            return o;
        }

        float tooth(float x){ return abs(frac(x)*2-1); }
        float torn(float x){
            return .055*tooth(x*2.7)+.021*tooth(x*9.2)+.009*tooth(x*23)+.004*tooth(x*61);
        }

        half4 frag(Out i):SV_Target{
            float3 d=normalize(i.ray);
            float h=d.y;
            float x=d.x+.43*d.z;
            half3 cream=half3(1,.925,.708);
            half3 teal=half3(.029,.234,.247);
            half3 coral=half3(1,.345,.207);
            float2 p=frac(float2(i.pos.x+i.pos.y,i.pos.x-i.pos.y)/7)-.5;
            float r=dot(p,p);
            float edge=h-.29+.65*torn(x+2);
            half dots=1-smoothstep(.115,.19,r);
            half3 c=lerp(half3(1,.654,.383),cream,smoothstep(.02,.24,h));
            c=lerp(c,teal,smoothstep(-.036,.05,edge-.057*dots));

            float sun=dot(d,normalize(float3(-.32,.163,1)));
            c=lerp(c,coral,smoothstep(.9939,.9943,sun));

            // Long, flat undersides and broken ridges cut across the sun.
            float high=torn(x+.51);
            float low=torn(x*1.35);
            float a=min(h-.084-.18*low,.053+high-h);
            float b=min(h-.153-.14*high,.114+low-h);
            half3 cloud=lerp(half3(1,.747,.455),cream,step(.017,high-.4*low));
            c=lerp(c,cloud,smoothstep(-.001,.001,max(a,b)));
            c*=1-.085*(1-smoothstep(.008,.033,r));
            #ifndef UNITY_COLORSPACE_GAMMA
                c=GammaToLinearSpace(c);
            #endif
            return half4(c,1);
        }
        ENDCG
    }
}
}
