package @PACKAGE@;

import com.fasterxml.jackson.annotation.JsonInclude;
import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.JsonNode;

/** A semantic-IR extension envelope, preserved as written. */
@JsonInclude(JsonInclude.Include.NON_NULL)
public record Extension(
        @JsonProperty("identity") java.lang.String identity,
        @JsonProperty("version") java.lang.String version,
        @JsonProperty("required") java.lang.Boolean required,
        @JsonProperty("capability") java.lang.String capability,
        @JsonProperty("payload") JsonNode payload) {}
